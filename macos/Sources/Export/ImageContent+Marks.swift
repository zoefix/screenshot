import CoreGraphics
import ScreenshotCore
import ScreenshotKit

extension ImageContent {
    /// What the editor makes of a stored picture: turned, flipped, cropped and with all marks painted into it.
    public func edited(with document: MarkDocument) throws -> ImageContent {
        guard let frame = document.frame() else { return try flattened(document) }
        // The marks are in points of the picture, wherever that was on the desktop.
        var own = self
        own.origin = .zero
        let isWhole = frame.turns == 0 && !frame.flipped && frame.crop == MarkArea(x: 0, y: 0, width: frame.width, height: frame.height)
        guard !isWhole else { return document.isEmpty() ? self : try own.flattened(document) }
        guard let turned = picture.turned(quarters: Int(frame.turns), flipped: frame.flipped) else { throw ExportError.memory }
        let left = Int((frame.crop.x * scale).rounded()).clamped(to: 0...(turned.width - 1))
        let top = Int((frame.crop.y * scale).rounded()).clamped(to: 0...(turned.height - 1))
        var content = self
        content.picture = turned
        content.region = PixelRect(
            x: left, y: top, width: Int((frame.crop.width * scale).rounded()).clamped(to: 1...(turned.width - left)),
            height: Int((frame.crop.height * scale).rounded()).clamped(to: 1...(turned.height - top)))
        content.origin = CGPoint(x: CGFloat(left) / scale, y: CGFloat(top) / scale)
        // Its own corners are gone, at least some of them.
        content.isShaped = false
        return document.isEmpty() ? content : try content.flattened(document)
    }

    /// One image out of several, one below the other or side by side, centered and as sharp as the sharpest.
    public static func combined(_ parts: [ImageContent], isVertical: Bool) throws -> ImageContent {
        guard let first = parts.first else { throw ExportError.nothingSelected }
        let scale = parts.map(\.scale).max() ?? first.scale
        let sizes = parts.map { part in
            CGSize(width: (part.size.width * scale).rounded(), height: (part.size.height * scale).rounded())
        }
        let widths = sizes.map(\.width), heights = sizes.map(\.height)
        let width = isVertical ? widths.max() ?? 0 : widths.reduce(0, +), height = isVertical ? heights.reduce(0, +) : heights.max() ?? 0
        guard width >= 1, height >= 1, width * height <= 400_000_000,
              let result = Bitmap(width: Int(width), height: Int(height), colorSpace: first.picture.colorSpace) else { throw ExportError.memory }
        try result.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: result.width, height: result.height, bitsPerComponent: 8, bytesPerRow: stride, space: result.colorSpace,
                bitmapInfo: Bitmap.info.rawValue) else { throw ExportError.memory }
            context.interpolationQuality = .high
            var offset: CGFloat = 0
            for (part, size) in zip(parts, sizes) {
                guard let image = part.picture.copy(part.region)?.image() else { throw ExportError.memory }
                let place = isVertical
                    ? CGRect(x: ((width - size.width) / 2).rounded(), y: height - offset - size.height, width: size.width, height: size.height)
                    : CGRect(x: offset, y: ((height - size.height) / 2).rounded(), width: size.width, height: size.height)
                context.draw(image, in: place)
                offset += isVertical ? size.height : size.width
            }
            context.flush()
        }
        return ImageContent(
            picture: result, region: PixelRect(x: 0, y: 0, width: result.width, height: result.height), scale: scale, origin: .zero,
            display: first.display)
    }
}
