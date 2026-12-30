import CScreenshotCore
import Foundation

/// Draws and encodes images in the shared core. Every call blocks and keeps several processor cores busy meanwhile.
public enum PixelCore {
    /// The size of the finished image in pixels.
    public static func size(contentWidth: Int, contentHeight: Int, look: Look) throws -> (width: Int, height: Int) {
        var width = 0, height = 0
        try check(look.withCore { sc_look_size(contentWidth, contentHeight, $0, &width, &height) })
        return (width, height)
    }

    /// Draws the finished image into rows of pixels, `stride` bytes apart. They need the size that `size` returns and
    /// must not overlap the content, the backdrop or the stamp.
    public static func render(
        _ content: PixelImage, look: Look, into output: UnsafeMutableRawPointer, width: Int, height: Int, stride: Int
    ) throws {
        var content = content.core
        var output = ScImageMut(
            data: output.assumingMemoryBound(to: UInt8.self), width: width, height: height, stride: stride)
        try check(look.withCore { sc_look_render(&content, $0, &output) })
    }

    /// Writes a PNG of the image, or of its finished look without ever holding that in memory. Without a profile the
    /// colors are declared as sRGB, and without `pixelsPerPoint` the file has no resolution. `effort` goes from 1, the
    /// fastest, to 9, the smallest.
    public static func png(
        _ image: PixelImage, look: Look? = nil, colorProfile: Data? = nil, pixelsPerPoint: Double = 0, effort: Int = 4
    ) throws -> Data {
        var image = image.core, png = ScBuffer()
        let status = withProfile(colorProfile) { profile, length in
            var options = ScPngOptions(
                icc_profile: profile, icc_length: length, pixels_per_point: pixelsPerPoint,
                effort: UInt8(clamping: effort))
            guard let look else { return sc_png_encode(&image, nil, &options, &png) }
            return look.withCore { sc_png_encode(&image, $0, &options, &png) }
        }
        return try data(from: png, status)
    }

    /// Writes a WebP of up to 16383 pixels in each direction. `quality` goes from 0 to 1.
    public static func webp(
        _ image: PixelImage, colorProfile: Data? = nil, quality: Double, lossless: Bool = false
    ) throws -> Data {
        var image = image.core, webp = ScBuffer()
        let status = withProfile(colorProfile) { profile, length in
            var options = ScWebpOptions(
                icc_profile: profile, icc_length: length, quality: Float(quality * 100), lossless: lossless)
            return sc_webp_encode(&image, &options, &webp)
        }
        return try data(from: webp, status)
    }

    private static func withProfile(_ profile: Data?, _ body: (UnsafePointer<UInt8>?, Int) -> ScStatus) -> ScStatus {
        guard let profile else { return body(nil, 0) }
        return profile.withUnsafeBytes { bytes in
            body(bytes.baseAddress?.assumingMemoryBound(to: UInt8.self), bytes.count)
        }
    }

    /// Wraps the core's memory without a copy; the data gives it back when it goes away.
    private static func data(from buffer: ScBuffer, _ status: ScStatus) throws -> Data {
        try check(status)
        guard let bytes = buffer.data else { throw CoreError.encodingFailed }
        return Data(bytesNoCopy: bytes, count: buffer.length, deallocator: .custom { _, _ in sc_buffer_free(buffer) })
    }

    private static func check(_ status: ScStatus) throws {
        switch status {
        case SC_OK: return
        case SC_INVALID_ARGUMENT: throw CoreError.invalidArgument
        case SC_ENCODING_FAILED: throw CoreError.encodingFailed
        default: throw CoreError.panicked
        }
    }
}
