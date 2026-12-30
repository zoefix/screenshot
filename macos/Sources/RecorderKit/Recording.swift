import CoreMedia
import CoreVideo
import Foundation
import IOSurface
import MovieKit
import ScreenshotKit

/// What is left of a recording.
struct RecordOutcome: Sendable {
    var result: RecordResult
    /// The first picture in small, BGRA.
    var poster: IOSurface?
}

/// One recording, from the first picture to the finished file. All of it happens on one queue, the one on which the
/// pictures arrive.
actor Recording {
    /// How often the app hears about the progress.
    private static let pulse = Duration.milliseconds(100)
    /// A picture that stays is written again after this time. The file is saved only as far as both picture and sound go.
    private static let longestStill = CMTime(value: 1, timescale: 1)
    /// What has to stay free on the disk, in bytes.
    private static let reserve: Int64 = 500 << 20
    /// The longest side of the small picture, in pixels.
    private static let posterSide = 640.0

    private nonisolated let queue = DispatchSerialQueue(label: AppIdentity.recorderBundleID + ".recording", qos: .userInteractive)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }

    private let job: RecordJob
    private let source: any RecordSource
    private let writer: MovieWriter
    private let report: @Sendable (RecordProgress) -> Void
    /// Called when it ends without being asked to.
    private let ended: @Sendable (RecordEnding, RecordOutcome?) -> Void

    private var clock = MovieClock()
    private var meters: [RecordResult.Sound: LevelMeter]
    /// The picture on the screen, and when it was written.
    private var latest: (picture: CVPixelBuffer, written: CMTime)?
    private var poster: IOSurface?
    private var heartbeat: Task<Void, Never>?
    private var activity: (any NSObjectProtocol)?
    private var isOver = false

    init(
        _ job: RecordJob, in folder: URL, source: any RecordSource = ScreenStream(), report: @escaping @Sendable (RecordProgress) -> Void,
        ended: @escaping @Sendable (RecordEnding, RecordOutcome?) -> Void
    ) throws {
        let sides = 2...16_384
        guard sides.contains(job.width), sides.contains(job.height), job.width.isMultiple(of: 2), job.height.isMultiple(of: 2),
              (1...240).contains(job.framesPerSecond), job.area.map({ $0.width >= 1 && $0.height >= 1 && $0.minX >= 0 && $0.minY >= 0 && $0.maxX.isFinite && $0.maxY.isFinite }) != false
        else { throw RecordError.badInput }
        guard Self.free(in: folder) > Self.reserve else { throw RecordError.diskFull }
        self.job = job
        self.source = source
        self.report = report
        self.ended = ended
        let sounds: [RecordResult.Sound] = (job.capturesSystemSound ? [.system] : []) + (job.microphone != nil ? [.microphone] : [])
        meters = Dictionary(uniqueKeysWithValues: sounds.map { ($0, LevelMeter()) })
        let format = VideoFormat(width: job.width, height: job.height, framesPerSecond: job.framesPerSecond, codec: job.codec)
        writer = try MovieWriter(file: folder.appending(path: "recording.mp4"), format: format, sounds: sounds)
    }

    // MARK: Commands

    func start() async throws {
        // Neither the display nor the Mac may fall asleep, and the system must not end the service while it is busy.
        activity = ProcessInfo.processInfo.beginActivity(
            options: [.userInitiated, .idleDisplaySleepDisabled, .automaticTerminationDisabled, .suddenTerminationDisabled], reason: "Recording the screen")
        do {
            try await source.start(job, on: queue) { [weak self] event in
                // Only passed on, on the queue it has arrived on.
                nonisolated(unsafe) let event = event
                self?.assumeIsolated { $0.receive(event) }
            }
        } catch {
            close()
            writer.cancel()
            throw error
        }
        heartbeat = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.pulse)
                await self?.beat()
            }
        }
    }

    func setPaused(_ isPaused: Bool) {
        if isPaused { clock.pause(at: Self.now) } else { clock.resume(at: Self.now) }
    }

    func stop() async throws -> RecordOutcome {
        guard !isOver else { throw RecordError.empty }
        return try await finish(at: Self.now)
    }

    func discard() async {
        guard !isOver else { return }
        isOver = true
        close()
        await source.stop()
        writer.cancel()
    }

    // MARK: Samples

    private func receive(_ event: StreamEvent) {
        guard !isOver else { return }
        switch event {
        case .picture(let sample): if let picture = sample.imageBuffer { show(picture, at: sample.presentationTimeStamp) }
        case .sound(let sample, let sound):
            meters[sound]?.listen(to: sample)
            guard let time = clock.time(of: sample.presentationTimeStamp, lasting: sample.duration) else { return }
            writer.append(sample, of: sound, at: time)
        case .end(let ending): end(ending)
        }
    }

    private func show(_ picture: CVPixelBuffer, at time: CMTime) {
        if !clock.isPaused { clock.begin(at: time) }
        if poster == nil { poster = small(picture) }
        if let place = clock.time(of: time) {
            writer.append(picture, at: place)
            latest = (picture, place)
        } else {
            // What the screen looks like when the pause is over, if nothing changes until then.
            latest = (picture, latest?.written ?? .negativeInfinity)
        }
    }

    private func small(_ picture: CVPixelBuffer) -> IOSurface? {
        let factor = min(Self.posterSide / Double(max(job.width, job.height)), 1)
        let width = max(Int(Double(job.width) * factor), 1), height = max(Int(Double(job.height) * factor), 1)
        guard let copy = try? PictureScaler(width: width, height: height, pixelFormat: kCVPixelFormatType_32BGRA).scaled(picture),
              let surface = CVPixelBufferGetIOSurface(copy)?.takeUnretainedValue() else { return nil }
        // Toll-free bridging needs the detour through AnyObject.
        return unsafeDowncast(surface as AnyObject, to: IOSurface.self)
    }

    private func beat() {
        guard !isOver else { return }
        if writer.error != nil { return end(Self.free(in: writer.file.deletingLastPathComponent()) > Self.reserve ? .failed : .diskFull) }
        guard Self.free(in: writer.file.deletingLastPathComponent()) > Self.reserve else { return end(.diskFull) }
        let length = clock.length(at: Self.now)
        if let latest, !clock.isPaused {
            // After a pause the first picture may be one from the pause.
            clock.begin(at: Self.now)
            if length - latest.written >= Self.longestStill {
                writer.append(latest.picture, at: length)
                self.latest = (latest.picture, length)
            }
        }
        report(RecordProgress(
            seconds: length.seconds, bytes: size, systemLevel: meters[.system]?.take(), microphoneLevel: meters[.microphone]?.take()))
    }

    // MARK: The end

    /// Without anybody having asked for it.
    private func end(_ ending: RecordEnding) {
        let time = Self.now
        Task {
            let outcome = try? await finish(at: time)
            ended(ending, outcome)
        }
    }

    private func finish(at time: CMTime) async throws -> RecordOutcome {
        guard !isOver else { throw RecordError.empty }
        isOver = true
        close()
        await source.stop()
        guard clock.hasBegun else {
            writer.cancel()
            throw RecordError.empty
        }
        let length = clock.length(at: time), frame = CMTime(value: 1, timescale: CMTimeScale(job.framesPerSecond))
        // A movie ends with its last picture, and that may have been there for a while.
        if let latest, length - latest.written > frame { writer.append(latest.picture, at: length - frame) }
        latest = nil
        do {
            try await writer.finish(at: length)
        } catch {
            // The second-by-second copy on the disk is still there and can be played.
            guard size > 0 else { throw error }
        }
        let result = RecordResult(
            file: writer.file.lastPathComponent, seconds: length.seconds, bytes: size, width: job.width, height: job.height, sounds: writer.sounds)
        return RecordOutcome(result: result, poster: poster)
    }

    private func close() {
        heartbeat?.cancel()
        heartbeat = nil
        if let activity { ProcessInfo.processInfo.endActivity(activity) }
        activity = nil
    }

    private var size: Int64 {
        let attributes = try? FileManager.default.attributesOfItem(atPath: writer.file.path)
        return (attributes?[.size] as? NSNumber)?.int64Value ?? 0
    }

    /// All samples carry the time of this clock.
    private static var now: CMTime { CMClock.hostTimeClock.time }

    private static func free(in folder: URL) -> Int64 {
        var status = statfs()
        guard statfs(folder.path, &status) == 0 else { return .max }
        return Int64(clamping: UInt64(status.f_bavail) * UInt64(status.f_bsize))
    }
}
