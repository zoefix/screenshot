import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit

/// Reads an image that this app has written itself. Those from elsewhere go through the encoder service.
public enum StoredImage {
    public static func load(_ file: URL, scale: CGFloat, isShaped: Bool = false) throws -> ImageContent {
        guard let source = CGImageSourceCreateWithURL(file as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary),
              let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCache: false] as CFDictionary),
              let space = image.colorSpace, space.model == .rgb,
              let bitmap = Bitmap(width: image.width, height: image.height, colorSpace: space) else { throw ExportError.unreadable }
        try bitmap.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: stride, space: space,
                bitmapInfo: Bitmap.info.rawValue) else { throw ExportError.memory }
            context.setBlendMode(.copy)
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            context.flush()
        }
        return ImageContent(
            picture: bitmap, region: PixelRect(x: 0, y: 0, width: bitmap.width, height: bitmap.height), scale: max(scale, 0.1), origin: .zero,
            isShaped: isShaped, display: CGMainDisplayID())
    }
}
