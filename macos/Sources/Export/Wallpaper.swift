import AppKit
import ImageIO
import ScreenshotKit

public enum Wallpaper {
    /// The desktop picture of a display, just large enough to cover the given size.
    public static func picture(for display: CGDirectDisplayID, covering size: (width: Int, height: Int), colorSpace: CGColorSpace) async -> Bitmap? {
        let url = await MainActor.run {
            NSScreen.screens.first { $0.displayID == display }.flatMap { NSWorkspace.shared.desktopImageURL(for: $0) }
        }
        guard let url, let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? Double, let height = properties[kCGImagePropertyPixelHeight] as? Double,
              width > 0, height > 0
        else { return nil }
        let factor = min(1, max(Double(size.width) / width, Double(size.height) / height))
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: false, kCGImageSourceThumbnailMaxPixelSize: Int((max(width, height) * factor).rounded(.up)),
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary),
              let picture = Bitmap(width: image.width, height: image.height, colorSpace: colorSpace) else { return nil }
        let isDrawn = picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: stride, space: colorSpace,
                bitmapInfo: Bitmap.info.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            return true
        }
        return isDrawn ? picture : nil
    }
}
