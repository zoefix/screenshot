import AVFoundation
import ScreenshotKit

/// How the pictures of a movie are written.
struct VideoFormat: Sendable, Equatable {
    /// Between two pictures that stand for themselves. A movie can be cut there without writing it anew.
    static let secondsBetweenKeyFrames = 2

    var width: Int
    var height: Int
    var framesPerSecond: Int
    var codec: VideoCodec

    /// The most a movie full of movement gets. A screen on which little changes needs a small part of it.
    var bitRate: Int {
        let pixels = Double(width * height) * Double(framesPerSecond)
        // Twice the pictures do not need twice the bits, because they are more alike.
        let bitsPerPixel = (codec == .h264 ? 0.14 : 0.09) * (30 / Double(max(framesPerSecond, 30))).squareRoot()
        return Int(min(max(pixels * bitsPerPixel, 1_000_000), 80_000_000))
    }

    /// The transfer function is that of the screen. Movies that claim another one look pale in the system's player.
    static let color: [String: Any] = [
        AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
        AVVideoTransferFunctionKey: AVVideoTransferFunction_IEC_sRGB,
        AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
    ]

    var settings: [String: Any] {
        var compression: [String: Any] = [
            AVVideoAverageBitRateKey: bitRate, AVVideoExpectedSourceFrameRateKey: framesPerSecond,
            AVVideoMaxKeyFrameIntervalDurationKey: Self.secondsBetweenKeyFrames, AVVideoAllowFrameReorderingKey: false,
        ]
        if codec == .h264 {
            compression[AVVideoProfileLevelKey] = AVVideoProfileLevelH264HighAutoLevel
            compression[AVVideoH264EntropyModeKey] = AVVideoH264EntropyModeCABAC
        }
        return [
            AVVideoCodecKey: codec == .h264 ? AVVideoCodecType.h264 : .hevc, AVVideoWidthKey: width, AVVideoHeightKey: height,
            AVVideoColorPropertiesKey: Self.color, AVVideoCompressionPropertiesKey: compression,
        ]
    }

    static let sound: [String: Any] = [
        AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2, AVEncoderBitRateKey: 160_000,
    ]
}
