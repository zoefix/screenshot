import Accelerate
import CoreMedia

/// How loud a sound was since somebody asked last.
struct LevelMeter {
    private var peak: Float = 0

    mutating func listen(to sample: CMSampleBuffer) {
        guard let format = sample.formatDescription?.audioStreamBasicDescription, format.mFormatID == kAudioFormatLinearPCM,
              format.mFormatFlags & kAudioFormatFlagIsFloat != 0, format.mBitsPerChannel == 32 else { return }
        try? sample.withAudioBufferList { buffers, _ in
            for buffer in buffers {
                guard let data = buffer.mData?.assumingMemoryBound(to: Float.self) else { continue }
                var loudest: Float = 0
                vDSP_maxmgv(data, 1, &loudest, vDSP_Length(buffer.mDataByteSize / 4))
                if loudest.isFinite { peak = max(peak, loudest) }
            }
        }
    }

    /// From 0 to 1, in steps that sound even: 50 dB below the loudest there can be is silence.
    mutating func take() -> Double {
        defer { peak = 0 }
        guard peak > 0 else { return 0 }
        return min(max(1 + 20 * log10(Double(peak)) / 50, 0), 1)
    }
}
