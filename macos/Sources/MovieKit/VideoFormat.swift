import AVFoundation
import ScreenshotKit
import VideoToolbox

/// How the pictures of a movie are written.
public struct VideoFormat: Sendable, Equatable {
    /// Between two pictures that stand for themselves. A movie can be cut there without writing it anew.
    public static let secondsBetweenKeyFrames = 2

    public var width: Int
    public var height: Int
    public var framesPerSecond: Int
    public var codec: VideoCodec
    /// Bits per second at most. A screen on which little changes needs a small part of them.
    public var bitRate: Int
    /// The pictures have parts that can be seen through. Not with H.264.
    public var hasAlpha = false
    /// ProRes instead, which takes as many bits as it needs.
    public var isLossless = false

    public init(width: Int, height: Int, framesPerSecond: Int, codec: VideoCodec, bitRate: Int? = nil) {
        self.width = width
        self.height = height
        self.framesPerSecond = framesPerSecond
        self.codec = codec
        self.bitRate = bitRate ?? Self.bitRate(width: width, height: height, framesPerSecond: framesPerSecond, codec: codec)
    }

    /// What a movie full of movement needs to look good.
    static func bitRate(width: Int, height: Int, framesPerSecond: Int, codec: VideoCodec) -> Int {
        let pixels = Double(width * height) * Double(framesPerSecond)
        // Twice the pictures do not need twice the bits, because they are more alike.
        let bitsPerPixel = (codec == .h264 ? 0.14 : 0.09) * (30 / Double(max(framesPerSecond, 30))).squareRoot()
        return Int(min(max(pixels * bitsPerPixel, 1_000_000), 80_000_000))
    }

    /// The transfer function is that of the screen. Movies that claim another one look pale in the system's player.
    nonisolated(unsafe) static let color: [String: Any] = [
        AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
        AVVideoTransferFunctionKey: AVVideoTransferFunction_IEC_sRGB,
        AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
    ]

    /// Without a chip for H.264, which only virtual machines are, the encoder keeps 14 pictures to itself. On a screen that does not
    /// change that is so much of a recording that nothing would be left of it after a sudden end. The simplest profile needs none.
    private static let profile = hasChip(for: kCMVideoCodecType_H264) ? AVVideoProfileLevelH264HighAutoLevel : AVVideoProfileLevelH264BaselineAutoLevel

    private static func hasChip(for codec: CMVideoCodecType) -> Bool {
        var list: CFArray?
        guard VTCopyVideoEncoderList(nil, &list) == noErr, let encoders = list as? [[CFString: Any]] else { return true }
        return encoders.contains { encoder in
            encoder[kVTVideoEncoderList_CodecType] as? UInt32 == codec && encoder[kVTVideoEncoderList_IsHardwareAccelerated] as? Bool == true
        }
    }

    public var settings: [String: Any] {
        guard !isLossless else {
            return [
                AVVideoCodecKey: hasAlpha ? AVVideoCodecType.proRes4444 : .proRes422, AVVideoWidthKey: width, AVVideoHeightKey: height,
                AVVideoColorPropertiesKey: Self.color,
            ]
        }
        var compression: [String: Any] = [
            AVVideoAverageBitRateKey: bitRate, AVVideoExpectedSourceFrameRateKey: framesPerSecond,
            AVVideoMaxKeyFrameIntervalDurationKey: Self.secondsBetweenKeyFrames, AVVideoAllowFrameReorderingKey: false,
        ]
        if codec == .h264 {
            compression[AVVideoProfileLevelKey] = Self.profile
            if Self.profile == AVVideoProfileLevelH264HighAutoLevel { compression[AVVideoH264EntropyModeKey] = AVVideoH264EntropyModeCABAC }
        }
        return [
            AVVideoCodecKey: codec == .h264 ? AVVideoCodecType.h264 : hasAlpha ? .hevcWithAlpha : .hevc, AVVideoWidthKey: width, AVVideoHeightKey: height,
            AVVideoColorPropertiesKey: Self.color, AVVideoCompressionPropertiesKey: compression,
        ]
    }

    /// As it is, for editing.
    nonisolated(unsafe) static let plainSound: [String: Any] = [
        AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2, AVLinearPCMBitDepthKey: 24,
        AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false,
    ]

    public nonisolated(unsafe) static let sound: [String: Any] = [
        AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2, AVEncoderBitRateKey: 160_000,
    ]
}
