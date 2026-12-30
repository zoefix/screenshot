import CoreMedia

extension CMSampleBuffer {
    var sampleRate: CMTimeScale {
        CMTimeScale(formatDescription?.audioStreamBasicDescription?.mSampleRate ?? 48_000)
    }

    /// The same sound at another time.
    func moved(to time: CMTime) -> CMSampleBuffer? {
        let timing = CMSampleTimingInfo(duration: CMTime(value: 1, timescale: sampleRate), presentationTimeStamp: time, decodeTimeStamp: .invalid)
        return try? CMSampleBuffer(copying: self, withNewTiming: [timing])
    }

    /// The same stretch of time without a sound in it.
    var silenced: CMSampleBuffer? {
        guard let length = dataBuffer?.dataLength, let silence = try? CMBlockBuffer(length: length, flags: .assureMemoryNow),
              (try? silence.fillDataBytes(with: 0)) != nil, let timings = try? sampleTimingInfos(), let sizes = try? sampleSizes() else { return nil }
        return try? CMSampleBuffer(
            dataBuffer: silence, formatDescription: formatDescription, numSamples: numSamples, sampleTimings: timings, sampleSizes: sizes)
    }
}
