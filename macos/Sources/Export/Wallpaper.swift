import AppKit
import ImageIO
import ScreenshotKit

/// The pictures behind images: the one on the desktop, and those of the user.
public enum Wallpaper {
    /// Just large enough to cover the given size. Nil when the backdrop is made of colors, or when its picture cannot be read.
    public static func picture(
        for backdrop: Backdrop, on display: CGDirectDisplayID, covering size: (width: Int, height: Int), colorSpace: CGColorSpace,
        from pictures: BackdropPictures = BackdropPictures()
    ) async -> Bitmap? {
        switch backdrop {
        case .gradient: return nil
        case .wallpaper:
            let file = await MainActor.run {
                NSScreen.screens.first { $0.displayID == display }.flatMap { NSWorkspace.shared.desktopImageURL(for: $0) }
            }
            return file.flatMap { picture(in: $0, covering: size, colorSpace: colorSpace) }
        case .picture(let id):
            // What can be seen through lies on white, or it would be black in a JPEG.
            return pictures.file(id).flatMap { picture(in: $0, covering: size, colorSpace: colorSpace, on: .white) }
        }
    }

    private static func picture(
        in file: URL, covering size: (width: Int, height: Int), colorSpace: CGColorSpace, on paper: CGColor? = nil
    ) -> Bitmap? {
        guard let source = CGImageSourceCreateWithURL(file as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary),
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
            let area = CGRect(x: 0, y: 0, width: image.width, height: image.height)
            if let paper {
                context.setFillColor(paper)
                context.fill(area)
            }
            context.draw(image, in: area)
            return true
        }
        return isDrawn ? picture : nil
    }
}
