import AVFoundation
import CoreMedia

/// Keeps a sound in step with the pictures. A writer puts one sample right behind the other whatever their times are, so that everything after a
/// gap would come too early, and it plays samples of another rate at another speed. Here silence fills the gaps, and everything gets the same
/// format. Only one thread may use it at a time.
final class SoundTrack {
    /// Nobody hears that a sound is early or late by so little.
    private static let tolerance = CMTime(value: 40, timescale: 1000)
    /// That of the system, whose sound can stay as it is.
    private static let format = AVAudioFormat(standardFormatWithSampleRate: 48_000, channels: 2)!
    private static let rate = CMTimeScale(48_000)
    /// In samples. A long silence comes in pieces.
    private static let longestPiece = 48_000

    let input: AVAssetWriterInput
    /// Until when there is sound or silence.
    private(set) var end: CMTime
    /// A sample has come.
    private(set) var hasSound = false
    /// For a microphone, and another one when that is exchanged.
    private var converter: AVAudioConverter?

    init(_ input: AVAssetWriterInput, from start: CMTime = .zero) {
        self.input = input
        end = start
    }

    func append(_ sample: CMSampleBuffer, at time: CMTime) {
        guard let sound = Self.isUsual(sample) ? sample : converted(sample) else { return }
        hasSound = true
        if time - end > Self.tolerance { fill(until: time) }
        // Where something is already, there is no room for more.
        guard CMTimeAbsoluteValue(time - end) <= Self.tolerance, input.isReadyForMoreMediaData, let moved = sound.moved(to: end), input.append(moved) else { return }
        go(on: sound.numSamples)
    }

    /// Silence, as far as it is not there yet.
    func fill(until time: CMTime) {
        var missing = Int(((time - end).seconds * Double(Self.rate)).rounded())
        while missing > 0, input.isReadyForMoreMediaData {
            let count = min(missing, Self.longestPiece)
            guard let silence = Self.sample(of: count, at: end), input.append(silence) else { return }
            go(on: count)
            missing -= count
        }
    }

    private func go(on samples: Int) { end = end + CMTime(value: CMTimeValue(samples), timescale: Self.rate) }

    // MARK: Format

    private static func isUsual(_ sample: CMSampleBuffer) -> Bool {
        sample.formatDescription.map { AVAudioFormat(cmAudioFormatDescription: $0) == format } ?? false
    }

    private func converted(_ sample: CMSampleBuffer) -> CMSampleBuffer? {
        guard let description = sample.formatDescription, sample.numSamples > 0 else { return nil }
        let given = AVAudioFormat(cmAudioFormatDescription: description)
        if converter?.inputFormat != given {
            converter = AVAudioConverter(from: given, to: Self.format)
            // Otherwise it would hold back the first samples.
            converter?.primeMethod = .none
            // One microphone is heard on both sides, and of many the first two are.
            converter?.channelMap = given.channelCount == 1 ? [0, 0] : [0, 1]
        }
        let room = Double(sample.numSamples) * Self.format.sampleRate / given.sampleRate + 64
        guard let converter, let samples = AVAudioPCMBuffer(pcmFormat: given, frameCapacity: AVAudioFrameCount(sample.numSamples)),
              let target = AVAudioPCMBuffer(pcmFormat: Self.format, frameCapacity: AVAudioFrameCount(room)) else { return nil }
        samples.frameLength = samples.frameCapacity
        guard (try? sample.copyPCMData(fromRange: 0..<sample.numSamples, into: samples.mutableAudioBufferList)) != nil else { return nil }
        // Nobody calls it but the converter, before it returns.
        nonisolated(unsafe) var isGiven = false
        nonisolated(unsafe) let source = samples
        converter.convert(to: target, error: nil) { _, status in
            status.pointee = isGiven ? .noDataNow : .haveData
            defer { isGiven = true }
            return isGiven ? nil : source
        }
        return target.frameLength > 0 ? Self.sample(of: Int(target.frameLength), at: end, target.floatChannelData) : nil
    }

    /// Silent without channels.
    private static func sample(of count: Int, at time: CMTime, _ channels: UnsafePointer<UnsafeMutablePointer<Float>>? = nil) -> CMSampleBuffer? {
        let size = count * MemoryLayout<Float>.size, sides = Int(format.channelCount)
        guard let block = try? CMBlockBuffer(length: sides * size, flags: .assureMemoryNow) else { return nil }
        for side in 0..<sides {
            let place = side * size..<(side + 1) * size
            let isFilled: Void? = if let channels {
                try? block[place].replaceDataBytes(with: UnsafeRawBufferPointer(start: channels[side], count: size))
            } else {
                try? block[place].fillDataBytes(with: 0)
            }
            guard isFilled != nil else { return nil }
        }
        let timing = CMSampleTimingInfo(duration: CMTime(value: 1, timescale: rate), presentationTimeStamp: time, decodeTimeStamp: .invalid)
        return try? CMSampleBuffer(
            dataBuffer: block, formatDescription: format.formatDescription, numSamples: count, sampleTimings: [timing],
            sampleSizes: [MemoryLayout<Float>.size])
    }
}
