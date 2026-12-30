import AVFoundation
import Foundation
import ScreenshotKit
@testable import MovieKit

/// A folder that is gone with the test.
final class TemporaryFolder: Sendable {
    let url = FileManager.default.temporaryDirectory.appending(path: "movie-tests-\(UUID().uuidString)", directoryHint: .isDirectory)

    init() throws { try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true) }
    deinit { try? FileManager.default.removeItem(at: url) }

    /// A movie whose left half gets brighter from second to second and whose right half stays black, with a tone for each
    /// sound track.
    func movie(seconds: Double, rate: Int = 30, width: Int = 320, height: Int = 200, sounds: Int = 1) async throws -> URL {
        let file = url.appending(path: "\(UUID().uuidString).mp4"), writer = try AVAssetWriter(outputURL: file, fileType: .mp4)
        let format = VideoFormat(width: width, height: height, framesPerSecond: rate, codec: .h264)
        let video = Handoff(writer.inputPixelBufferReceiver(
            for: AVAssetWriterInput(mediaType: .video, outputSettings: format.settings), pixelBufferAttributes: nil))
        let tracks = (0..<sounds).map { _ in
            Handoff(writer.inputReceiver(for: AVAssetWriterInput(mediaType: .audio, outputSettings: VideoFormat.sound)))
        }
        try writer.start()
        writer.startSession(atSourceTime: .zero)
        // Each for itself: the writer lets one of them wait until the others have come as far.
        try await withThrowingTaskGroup(of: Void.self) { group in
            group.addTask {
                let video = try video.take()
                for index in 0..<Int(seconds * Double(rate)) {
                    let brightness = Self.brightness(at: Double(index) / Double(rate))
                    try await video.append(
                        CVReadOnlyPixelBuffer(unsafeBuffer: picture(width: width, height: height, brightness: brightness)),
                        with: CMTime(value: Int64(index), timescale: CMTimeScale(rate)))
                }
                video.finish()
            }
            for (number, track) in tracks.enumerated() {
                group.addTask {
                    let track = try track.take()
                    for index in 0..<Int(seconds * 50) {
                        try await track.append(CMReadySampleBuffer(unsafeBuffer: tone(at: Double(index) / 50, frequency: 440 * Float(number + 1))))
                    }
                    track.finish()
                }
            }
            do {
                while try await group.next() != nil {}
            } catch {
                writer.cancelWriting()
                throw error
            }
        }
        writer.endSession(atSourceTime: CMTime(seconds: seconds, preferredTimescale: 600))
        await writer.finishWriting()
        guard writer.status == .completed else { throw writer.error ?? MovieError.failed }
        return file
    }

    static func brightness(at time: Double) -> UInt8 { UInt8(min(40 + 40 * Int(time), 240)) }
}

private func picture(width: Int, height: Int, brightness: UInt8) throws -> sending CVPixelBuffer {
    var buffer: CVPixelBuffer?
    let attributes = [kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary] as CFDictionary
    CVPixelBufferCreate(nil, width, height, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, attributes, &buffer)
    guard let buffer else { throw MovieError.failed }
    CVPixelBufferLockBaseAddress(buffer, [])
    defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
    for plane in 0...1 {
        let bytes = CVPixelBufferGetBaseAddressOfPlane(buffer, plane)!, stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane)
        for row in 0..<CVPixelBufferGetHeightOfPlane(buffer, plane) {
            memset(bytes + row * stride, plane == 0 ? 16 : 128, width)
            if plane == 0 { memset(bytes + row * stride, Int32(brightness), width / 2) }
        }
    }
    return buffer
}

private func tone(at time: Double, frequency: Float) throws -> sending CMSampleBuffer {
    let count = 960
    let description = AudioStreamBasicDescription(
        mSampleRate: 48_000, mFormatID: kAudioFormatLinearPCM, mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked, mBytesPerPacket: 8,
        mFramesPerPacket: 1, mBytesPerFrame: 8, mChannelsPerFrame: 2, mBitsPerChannel: 32, mReserved: 0)
    let wave = (0..<count).flatMap { index in
        let value = 0.4 * sin(2 * .pi * frequency * Float(time * 48_000 + Double(index)) / 48_000)
        return [value, value]
    }
    let bytes = wave.withUnsafeBytes { Data($0) }, block = try CMBlockBuffer(length: bytes.count)
    try bytes.withUnsafeBytes { try block.replaceDataBytes(with: $0) }
    return try CMSampleBuffer(
        dataBuffer: block, formatDescription: CMAudioFormatDescription(audioStreamBasicDescription: description), numSamples: count,
        sampleTimings: [CMSampleTimingInfo(
            duration: CMTime(value: 1, timescale: 48_000), presentationTimeStamp: CMTime(value: Int64((time * 48_000).rounded()), timescale: 48_000), decodeTimeStamp: .invalid)],
        sampleSizes: [8])
}

/// What a finished movie looks and sounds like.
struct Contents {
    var seconds: Double
    var width = 0
    var height = 0
    var codec: FourCharCode = 0
    var pictures = 0
    var sounds: Int
    var bytes: Int

    init(_ file: URL) async throws {
        let asset = AVURLAsset(url: file)
        seconds = try await asset.load(.duration).seconds
        sounds = try await asset.loadTracks(withMediaType: .audio).count
        bytes = try file.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        guard let track = try await asset.loadTracks(withMediaType: .video).first else { return }
        let size = try await track.load(.naturalSize)
        (width, height) = (Int(size.width), Int(size.height))
        codec = try await track.load(.formatDescriptions)[0].mediaSubType.rawValue
        let reader = try AVAssetReader(asset: asset), provider = reader.outputProvider(for: AVAssetReaderTrackOutput(track: track, outputSettings: nil))
        try reader.start()
        while let sample = try await provider.next() { pictures += sample.withUnsafeSampleBuffer { $0.numSamples } }
        withExtendedLifetime(reader) {}
    }

    /// The brightness in the middle of the left and of the right half at a certain second, from 0 to 255.
    static func brightness(of file: URL, at second: Double) async throws -> (left: Int, right: Int) {
        let picture = try await MovieExporter.picture(of: file, at: second, fitting: CGSize(width: 1000, height: 1000))
        func value(_ x: Int) -> Int {
            var pixel: UInt8 = 0
            let context = CGContext(data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 1, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0)
            context?.draw(picture, in: CGRect(x: -x, y: -picture.height / 2, width: picture.width, height: picture.height))
            return Int(pixel)
        }
        return (value(picture.width / 4), value(picture.width * 3 / 4))
    }
}
