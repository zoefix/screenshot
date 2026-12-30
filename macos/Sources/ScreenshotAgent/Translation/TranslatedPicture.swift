import CoreGraphics
import Export
import ScreenshotCore
import ScreenshotKit

/// Puts translations into a copy of the picture for good: the same size, the same colors, and pixel by pixel what is on the
/// screen.
nonisolated enum TranslatedPicture {
    struct Patch: Sendable {
        /// Has the pixels, transparent wherever the original shows through.
        let atlas: Bitmap
        let place: CGRect
        /// Where they belong in the picture, just as large.
        let area: CGRect
    }

    @concurrent
    static func make(_ content: ImageContent, _ patches: [Patch]) async throws -> ImageContent {
        let result = try content.cut(), picture = result.picture
        guard !patches.isEmpty else { return result }
        try picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: picture.colorSpace, bitmapInfo: Bitmap.info.rawValue) else { throw ExportError.memory }
            context.interpolationQuality = .none
            for patch in patches { draw(patch, in: context) }
            context.flush()
        }
        return result
    }

    private static func draw(_ patch: Patch, in context: CGContext) {
        let place = patch.place, area = patch.area, space = patch.atlas.colorSpace
        let region = PixelRect(
            x: Int(place.minX.rounded()), y: Int(place.minY.rounded()), width: Int(place.width.rounded()), height: Int(place.height.rounded()))
        guard region.width > 0, region.height > 0 else { return }
        patch.atlas.read(region) { image in
            // The last row ends with its last pixel: what follows may lie outside of the surface.
            let length = image.stride * (image.height - 1) + image.width * 4
            guard let provider = CGDataProvider(dataInfo: nil, data: image.data, size: length, releaseData: { _, _, _ in }),
                  let pixels = CGImage(
                    width: image.width, height: image.height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: image.stride, space: space,
                    bitmapInfo: Bitmap.info, provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent) else { return }
            // Core Graphics counts from the bottom.
            let top = area.minY.rounded(), height = CGFloat(image.height)
            context.draw(pixels, in: CGRect(
                x: area.minX.rounded(), y: CGFloat(context.height) - top - height, width: CGFloat(image.width), height: height))
        }
    }
}
