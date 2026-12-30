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
}
