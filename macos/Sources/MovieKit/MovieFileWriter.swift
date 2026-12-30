import AVFoundation
import ScreenshotKit

/// Writes what is left of a movie as a movie again, without touching the pictures if they can stay as they are.
struct MovieFileWriter {
    private static let attempts = 4

    let source: MovieSource
    let job: MovieJob
    let wallpaper: Bitmap?
    let file: URL
    let progress: @Sendable (Double) -> Void

    func write() async throws {
        if keepsPictures { return try await write(nil) }
        var plan = try PicturePlan(source, job)
        for _ in 0..<Self.attempts {
            try await write(plan.format)
            guard let largest = job.largestSize, let size = try file.resourceValues(forKeys: [.fileSizeKey]).fileSize, size > largest else { return }
            plan.shrink(by: Double(largest) / Double(size))
            try FileManager.default.removeItem(at: file)
        }
        throw MovieError.tooLarge
    }

    /// Cutting something off at the beginning needs new pictures. Otherwise what was cut off would still be in the file, and
    /// that may be just what nobody should see.
    private var keepsPictures: Bool {
        let isSameFormat = source.codec == job.format || source.codec == .hevc && job.format == .mov
        return isSameFormat && source.isFromBeginning && source.crop == nil && job.look == nil && job.speed == 1 && job.largestSize == nil
            && job.framesPerSecond == nil && (job.width ?? source.width) >= source.width
    }

    /// Nil copies the pictures as they are.
    private func write(_ format: VideoFormat?) async throws {
        let writer = try AVAssetWriter(outputURL: file, fileType: job.format.fileExtension == "mov" ? .mov : .mp4)
        writer.shouldOptimizeForNetworkUse = true
        do {
            let pictures: @Sendable () async throws -> Void
            if let format {
                let input = AVAssetWriterInput(mediaType: .video, outputSettings: format.settings)
                let receiver = Handoff(writer.inputPixelBufferReceiver(for: input, pixelBufferAttributes: nil))
                pictures = { try await encode(format, into: receiver.take()) }
            } else {
                let input = AVAssetWriterInput(mediaType: .video, outputSettings: nil, sourceFormatHint: source.videoFormat)
                let receiver = Handoff(writer.inputReceiver(for: input))
                pictures = { try await copy(into: receiver.take()) }
            }
            var sound: (@Sendable () async throws -> Void)?
            if !source.sounds.isEmpty {
                let input = AVAssetWriterInput(mediaType: .audio, outputSettings: job.format == .proRes ? VideoFormat.plainSound : VideoFormat.sound)
                let receiver = Handoff(writer.inputReceiver(for: input))
                sound = { try await mix(into: receiver.take()) }
            }
            try writer.start()
            writer.startSession(atSourceTime: .zero)
            // Reading blocks its thread until the system has something, and for that the system needs a thread, too. There are only as
            // many for all tasks as the processor has cores, so these two bring their own.
            try await withThrowingTaskGroup(of: Void.self) { group in
                group.addTask(executorPreference: Self.queue("pictures"), operation: pictures)
                if let sound { group.addTask(executorPreference: Self.queue("sound"), operation: sound) }
                do {
                    while try await group.next() != nil {}
                } catch {
                    // The writer lets one of them wait until the other has come as far. That one would wait forever now, because
                    // nothing else wakes it up, not even that it is canceled.
                    writer.cancelWriting()
                    throw error
                }
            }
            writer.endSession(atSourceTime: source.duration)
            await writer.finishWriting()
            guard writer.status == .completed else { throw writer.error ?? MovieError.failed }
        } catch {
            if writer.status == .writing { writer.cancelWriting() }
            throw error
        }
    }

    private static func queue(_ name: String) -> DispatchSerialQueue {
        DispatchSerialQueue(label: AppIdentity.bundleID + ".movie." + name, qos: .userInitiated)
    }

    private func copy(into receiver: AVAssetWriterInput.SampleBufferReceiver) async throws {
        let (reader, provider) = try await source.encodedPictures()
        while let sample = try await provider.next() {
            try Task.checkCancellation()
            report(sample.presentationTimeStamp)
            try await receiver.append(sample)
        }
        receiver.finish()
        withExtendedLifetime(reader) {}
    }

    private func encode(_ format: VideoFormat, into receiver: AVAssetWriterInput.PixelBufferReceiver) async throws {
        let (reader, provider) = try source.pictures(), change = try change(format)
        var thinner = PictureThinner(framesPerSecond: Double(format.framesPerSecond))
        while let sample = try await provider.next() {
            try Task.checkCancellation()
            let time = sample.presentationTimeStamp
            guard thinner.keeps(time.seconds), let picture = CMReadySampleBuffer<CVReadOnlyPixelBuffer>(sample)?.content else { continue }
            report(time)
            let changed = try change.map { change in
                try picture.withUnsafeBuffer { buffer in
                    // A new one every time, which nobody touches any more.
                    nonisolated(unsafe) let changed = try change(buffer)
                    return CVReadOnlyPixelBuffer(unsafeBuffer: changed)
                }
            }
            try await receiver.append(changed ?? picture, with: time)
        }
        receiver.finish()
        withExtendedLifetime(reader) {}
    }

    /// What has to be done with every picture. Nil when it can go on as it is.
    private func change(_ format: VideoFormat) throws -> ((CVPixelBuffer) throws -> CVPixelBuffer)? {
        if let look = job.look {
            let stage = try PictureStage(
                picture: source.pictureSize, crop: source.crop, look: look, scale: job.scale, wallpaper: wallpaper, size: (format.width, format.height),
                isOpaque: !format.hasAlpha)
            guard !format.hasAlpha else { return { try stage.staged($0) } }
            let packer = try PicturePacker(width: format.width, height: format.height)
            return { try packer.packed(try stage.staged($0)) }
        }
        guard source.crop != nil || format.width != source.width || format.height != source.height else { return nil }
        let scaler = try PictureScaler(
            width: format.width, height: format.height, pixelFormat: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, crop: source.crop)
        return { try scaler.scaled($0) }
    }

    private func mix(into receiver: AVAssetWriterInput.SampleBufferReceiver) async throws {
        guard let (reader, provider) = try source.sound() else { return receiver.finish() }
        while let sample = try await provider.next() {
            try Task.checkCancellation()
            try await receiver.append(sample)
        }
        receiver.finish()
        withExtendedLifetime(reader) {}
    }

    private func report(_ time: CMTime) { progress(min(max(time.seconds / source.duration.seconds, 0), 1)) }
}

/// Hands something that only one task may use over to that task.
final class Handoff<Value>: @unchecked Sendable {
    private var value: Value?

    init(_ value: sending Value) { self.value = value }

    /// May be called once, by the task that uses the value from then on.
    func take() throws -> sending Value {
        guard let value else { throw MovieError.failed }
        self.value = nil
        nonisolated(unsafe) let result = value
        return result
    }
}
