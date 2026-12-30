import CScreenshotCore

/// How to make a part of an image unreadable for good.
public struct Redaction: Sendable, Equatable {
    public enum Mode: Sendable { case pixelate, blur, fill }

    public var mode: Mode
    /// 0 to 1. Even 0 leaves no text of normal size readable.
    public var strength: Double
    /// Pixels per point.
    public var scale: Double
    /// Disturbs the result, so that nobody can compare it with drawn text. The same seed gives the same result.
    public var seed: UInt64
    /// `0xRRGGBB`, for `fill`.
    public var color: UInt32

    public init(mode: Mode, strength: Double, scale: Double, seed: UInt64, color: UInt32 = 0) {
        self.mode = mode
        self.strength = strength
        self.scale = scale
        self.seed = seed
        self.color = color
    }
}

extension PixelCore {
    /// Overwrites the area as far as it lies in the image. Only pixels inside of it have an influence on the result.
    /// When this throws, nothing has been overwritten.
    public static func redact(
        _ pixels: UnsafeMutableRawPointer, width: Int, height: Int, stride: Int, area: PixelRect, _ redaction: Redaction
    ) throws {
        // Never another area than the one that was meant.
        guard let x = Int32(exactly: area.x), let y = Int32(exactly: area.y),
              let columns = Int32(exactly: area.width), let rows = Int32(exactly: area.height)
        else { throw CoreError.invalidArgument }
        var image = ScImageMut(
            data: pixels.assumingMemoryBound(to: UInt8.self), width: width, height: height, stride: stride)
        var options = ScRedaction(
            mode: redaction.mode.core, strength: redaction.strength, scale: redaction.scale, seed: redaction.seed,
            color: redaction.color)
        try CoreError.check(sc_redact(&image, ScRect(x: x, y: y, width: columns, height: rows), &options))
    }
}

extension Redaction.Mode {
    fileprivate var core: Int32 {
        switch self {
        case .pixelate: SC_REDACT_PIXELATE
        case .blur: SC_REDACT_BLUR
        case .fill: SC_REDACT_FILL
        }
    }
}

extension CoreError {
    static func check(_ status: ScStatus) throws {
        switch status {
        case SC_OK: return
        case SC_INVALID_ARGUMENT: throw CoreError.invalidArgument
        case SC_ENCODING_FAILED: throw CoreError.encodingFailed
        default: throw CoreError.panicked
        }
    }
}
