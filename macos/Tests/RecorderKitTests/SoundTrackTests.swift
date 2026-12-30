import AVFoundation
import CoreMedia
import Foundation
import MovieKit
import Testing
@testable import RecorderKit

/// Whatever happens to a sound, everything in it has to be heard at the moment at which it was made.
@Suite(.timeLimit(.minutes(2))) struct SoundTrackTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    /// A movie of 4 seconds. `sample` gives the sound that comes at a time, 50 times a second, if there is any.
    private func movie(_ sample: (Double) throws -> CMSampleBuffer?, end: ((MovieWriter) -> Void)? = nil) async throws -> URL {
        let format = VideoFormat(width: 160, height: 100, framesPerSecond: 30, codec: .h264)
        let writer = try MovieWriter(file: folder.url.appending(path: UUID().uuidString + ".mp4"), format: format, sounds: [.microphone])
        for index in 0..<200 {
            let seconds = Double(index) / 50, time = CMTime(value: CMTimeValue(index), timescale: 50)
            if index.isMultiple(of: 2) {
                let image = try picture(width: 160, height: 100, brightness: UInt8(40 + index % 100))
                // It does not want everything at once.
                var attempts = 0
                while !writer.append(image, at: time), attempts < 400 {
                    attempts += 1
                    try await Task.sleep(for: .milliseconds(5))
                }
            }
            if let sound = try sample(seconds) { writer.append(sound, of: .microphone, at: time) }
            writer.catchUp(with: time)
            if index.isMultiple(of: 10) { try await Task.sleep(for: .milliseconds(10)) }
        }
        end?(writer)
        try await writer.finish(at: CMTime(value: 4, timescale: 1))
        return writer.file
    }

    /// Something quiet, and something loud from the third second on for a fifth of a second.
    private func sound(at seconds: Double, rate: Double = 48_000, channels: Int = 2) throws -> CMSampleBuffer {
        let isLoud = seconds >= 2.999 && seconds < 3.199
        return try noise(at: CMTime(seconds: seconds, preferredTimescale: 48_000), loudness: isLoud ? 0.6 : 0.01, rate: rate, channels: channels)
    }

    private func expectInStep(_ file: URL) async throws {
        let loud = try await loudParts(of: file), part = try #require(loud.first)
        #expect(loud.count == 1 && abs(part.lowerBound - 3) < 0.06 && abs(part.upperBound - 3.2) < 0.06, "\(loud)")
        let tracks = try await AVURLAsset(url: file).loadTracks(withMediaType: .audio)
        #expect(try await abs(#require(tracks.first).load(.timeRange).end.seconds - 4) < 0.1)
    }

    @Test func aGapIsSilent() async throws {
        try await expectInStep(movie { $0 >= 0.5 && $0 < 1.7 ? nil : try sound(at: $0) })
    }

    @Test func manySmallGapsDoNotAddUp() async throws {
        try await expectInStep(movie { ($0 * 50).rounded().truncatingRemainder(dividingBy: 5) == 0 ? nil : try sound(at: $0) })
    }

    @Test func itMayBeginLate() async throws {
        try await expectInStep(movie { $0 < 1.2 ? nil : try sound(at: $0) })
    }

    /// Someone puts on headphones, and their microphone takes the place of the other one.
    @Test(arguments: [(24_000.0, 1), (16_000, 1), (44_100, 2), (48_000, 1), (48_000, 6)])
    func anotherMicrophoneSoundsTheSame(rate: Double, channels: Int) async throws {
        try await expectInStep(movie { $0 < 1 ? try sound(at: $0) : $0 < 1.4 ? nil : try sound(at: $0, rate: rate, channels: channels) })
    }

    /// Nobody may take more than there is time for.
    @Test func whatComesTwiceIsHeardOnce() async throws {
        try await expectInStep(movie { try sound(at: $0 >= 1 && $0 < 2 ? $0 - 0.5 : $0) })
    }

    /// Otherwise the writer would wait for it for good, and keep all pictures in memory meanwhile.
    @Test(arguments: [0.0, 0.4]) func aSoundThatEndsDoesNotHoldUpThePictures(last: Double) async throws {
        var size: Int64 = 0
        let file = try await movie({ $0 < last ? try sound(at: $0) : nil }) { writer in
            size = ((try? FileManager.default.attributesOfItem(atPath: writer.file.path))?[.size] as? Int64) ?? 0
        }
        #expect(try await loudParts(of: file).isEmpty)
        // As it was before the end: this is what is left after a crash.
        #expect(size > 2000)
        #expect(try await MovieContents(file).pictures > 90)
    }
}

/// 20 milliseconds that sound like nothing in particular, as a microphone delivers them.
private func noise(at time: CMTime, loudness: Float, rate: Double, channels: Int) throws -> CMSampleBuffer {
    let count = Int(rate / 50), frame = 4 * channels
    let description = AudioStreamBasicDescription(
        mSampleRate: rate, mFormatID: kAudioFormatLinearPCM, mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        mBytesPerPacket: UInt32(frame), mFramesPerPacket: 1, mBytesPerFrame: UInt32(frame), mChannelsPerFrame: UInt32(channels), mBitsPerChannel: 32,
        mReserved: 0)
    let first = time.seconds * rate
    var wave: [Float] = []
    for index in 0..<count {
        let phase = 2 * Double.pi * 440 * (first + Double(index)) / rate
        wave += [Float](repeating: loudness * Float(sin(phase)), count: channels)
    }
    let block = try CMBlockBuffer(length: count * frame)
    try wave.withUnsafeBytes { try block.replaceDataBytes(with: $0) }
    var layout = AudioChannelLayout()
    layout.mChannelLayoutTag = kAudioChannelLayoutTag_DiscreteInOrder | UInt32(channels)
    var format: CMAudioFormatDescription?
    // More than two channels need a layout.
    let size = channels > 2 ? MemoryLayout<AudioChannelLayout>.size : 0
    CMAudioFormatDescriptionCreate(
        allocator: nil, asbd: [description], layoutSize: size, layout: size > 0 ? withUnsafePointer(to: &layout) { $0 } : nil, magicCookieSize: 0,
        magicCookie: nil, extensions: nil, formatDescriptionOut: &format)
    return try CMSampleBuffer(
        dataBuffer: block, formatDescription: format!, numSamples: count,
        sampleTimings: [CMSampleTimingInfo(duration: CMTime(value: 1, timescale: CMTimeScale(rate)), presentationTimeStamp: time, decodeTimeStamp: .invalid)],
        sampleSizes: [frame])
}
