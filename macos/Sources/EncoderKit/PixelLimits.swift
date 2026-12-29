import CoreVideo
import Foundation
import IOSurface
import ScreenshotCore

/// What an image may be like, wherever it comes from.
enum PixelLimits {
    /// Beyond any long capture, and still within what JPEG can describe.
    static let longestSide = 65_500
    /// For images from elsewhere: as pixels in memory they would take up 800 MB.
    static let mostPixels = 200_000_000

    static func allow(width: Int, height: Int) -> Bool {
        (1...longestSide).contains(width) && (1...longestSide).contains(height) && width * height <= mostPixels
    }
}

extension IOSurface {
    /// Lends the pixels of a picture that another process has sent, if it is one.
    func read<Result>(_ body: (PixelImage) throws -> Result) throws -> Result {
        let sides = 1...PixelLimits.longestSide
        guard pixelFormat == kCVPixelFormatType_32BGRA, planeCount == 0, bytesPerElement == 4, sides.contains(width),
              sides.contains(height), bytesPerRow >= width * 4,
              allocationSize >= bytesPerRow * (height - 1) + width * 4,
              lock(options: .readOnly, seed: nil) == KERN_SUCCESS
        else { throw EncoderError.badInput }
        defer { unlock(options: .readOnly, seed: nil) }
        return try body(PixelImage(data: baseAddress, width: width, height: height, stride: bytesPerRow))
    }
}
