import AVFoundation
import Foundation
import ScreenshotKit
import Synchronization
@testable import RecorderKit

/// A folder that is gone with the test.
final class TemporaryFolder: Sendable {
    let url = FileManager.default.temporaryDirectory.appending(path: "recorder-tests-\(UUID().uuidString)", directoryHint: .isDirectory)

    init() throws { try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true) }
    deinit { try? FileManager.default.removeItem(at: url) }

    func bookmark() throws -> Data { try url.bookmarkData() }
}

/// A picture of one brightness.
func picture(width: Int, height: Int, brightness: UInt8) throws -> CVPixelBuffer {
    var buffer: CVPixelBuffer?
    let attributes = [kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary] as CFDictionary
    CVPixelBufferCreate(nil, width, height, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, attributes, &buffer)
    guard let buffer else { throw CocoaError(.coderInvalidValue) }
    CVPixelBufferLockBaseAddress(buffer, [])
    defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
    memset(CVPixelBufferGetBaseAddressOfPlane(buffer, 0)!, Int32(brightness), CVPixelBufferGetBytesPerRowOfPlane(buffer, 0) * height)
    memset(CVPixelBufferGetBaseAddressOfPlane(buffer, 1)!, 128, CVPixelBufferGetBytesPerRowOfPlane(buffer, 1) * height / 2)
    return buffer
}

func sample(_ picture: CVPixelBuffer, at time: CMTime) throws -> CMSampleBuffer {
    let format = try CMVideoFormatDescription(imageBuffer: picture)
    return try CMSampleBuffer(
        imageBuffer: picture, formatDescription: format, sampleTiming: CMSampleTimingInfo(duration: .invalid, presentationTimeStamp: time, decodeTimeStamp: .invalid))
}

/// 20 milliseconds of a tone, stereo, as the system delivers it.
func tone(at time: CMTime, loudness: Float, frequency: Float = 440) throws -> CMSampleBuffer {
    let count = 960
    var description = AudioStreamBasicDescription(
        mSampleRate: 48_000, mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked | kAudioFormatFlagIsNonInterleaved, mBytesPerPacket: 4, mFramesPerPacket: 1,
        mBytesPerFrame: 4, mChannelsPerFrame: 2, mBitsPerChannel: 32, mReserved: 0)
    let first = Float(time.seconds.truncatingRemainder(dividingBy: 1)) * 48_000
    let wave = (0..<count).map { loudness * sin(2 * .pi * frequency * (first + Float($0)) / 48_000) }
    let bytes = (wave + wave).withUnsafeBytes { Data($0) }
    let block = try CMBlockBuffer(length: bytes.count)
    try bytes.withUnsafeBytes { try block.replaceDataBytes(with: $0) }
    return try CMSampleBuffer(
        dataBuffer: block, formatDescription: CMAudioFormatDescription(audioStreamBasicDescription: description), numSamples: count,
        sampleTimings: [CMSampleTimingInfo(duration: CMTime(value: 1, timescale: 48_000), presentationTimeStamp: time, decodeTimeStamp: .invalid)],
        sampleSizes: [4])
}

/// A screen that shows a new picture 30 times per second for a while, and plays a tone all the time.
final class FakeScreen: RecordSource {
    let moves: ClosedRange<Double>
    private let task = Mutex<Task<Void, Never>?>(nil)
    private let receive = Mutex<(@Sendable (StreamEvent) -> Void)?>(nil)
    private let queue = Mutex<DispatchQueue?>(nil)

    init(moves: ClosedRange<Double> = 0...60) { self.moves = moves }

    func start(_ job: RecordJob, on queue: DispatchQueue, _ receive: @escaping @Sendable (StreamEvent) -> Void) async throws {
        self.queue.withLock { $0 = queue }
        self.receive.withLock { $0 = receive }
        let moves = moves
        task.withLock {
            $0 = Task {
                let start = CMClock.hostTimeClock.time
                for index in 0... {
                    guard !Task.isCancelled else { return }
                    let time = start + CMTime(value: Int64(index), timescale: 50), seconds = Double(index) / 50
                    queue.async {
                        if index == 0 || (moves.contains(seconds) && index.isMultiple(of: 2)),
                           let image = try? picture(width: job.width, height: job.height, brightness: UInt8(40 + index % 150)), let sample = try? sample(image, at: time) {
                            receive(.picture(sample))
                        }
                        if job.capturesSystemSound, let sound = try? tone(at: time, loudness: 0.5) { receive(.sound(sound, .system)) }
                        if job.microphone != nil, let sound = try? tone(at: time, loudness: 0.1, frequency: 880) { receive(.sound(sound, .microphone)) }
                    }
                    try? await Task.sleep(for: .milliseconds(20))
                }
            }
        }
    }

    func stop() async { task.withLock { $0?.cancel() } }

    func end(_ ending: RecordEnding) {
        guard let queue = queue.withLock({ $0 }), let receive = receive.withLock({ $0 }) else { return }
        queue.async { receive(.end(ending)) }
    }
}

/// What a movie consists of.
struct MovieContents {
    var seconds: Double
    var pictures: Int
    var lastPicture: Double
    var sounds: Int
    var hasFragments: Bool

    init(_ file: URL) async throws {
        let asset = AVURLAsset(url: file)
        seconds = try await asset.load(.duration).seconds
        hasFragments = try await asset.load(.containsFragments)
        sounds = try await asset.loadTracks(withMediaType: .audio).count
        let track = try await asset.loadTracks(withMediaType: .video)[0]
        let reader = try AVAssetReader(asset: asset), output = AVAssetReaderTrackOutput(track: track, outputSettings: nil)
        reader.add(output)
        reader.startReading()
        (pictures, lastPicture) = (0, 0)
        while let sample = output.copyNextSampleBuffer() {
            guard sample.numSamples > 0 else { continue }
            pictures += sample.numSamples
            lastPicture = max(lastPicture, sample.presentationTimeStamp.seconds)
        }
    }
}
