import QuartzCore
import ScreenshotCore
import ScreenshotKit

/// Shows a bitmap of any size. Graphics processors take at most 16,384 pixels in one direction, so a longer capture is
/// shown in pieces.
nonisolated final class BitmapLayer: CALayer {
    private static let limit = 16_384
    private static let piece = 8192

    /// The pieces and where they are, as parts of the whole.
    private var pieces: [(layer: CALayer, place: CGRect)] = []
    private var shown: Bitmap?

    func show(_ bitmap: Bitmap?) {
        guard bitmap !== shown else { return }
        shown = bitmap
        pieces.forEach { $0.layer.removeFromSuperlayer() }
        pieces = []
        guard let bitmap, max(bitmap.width, bitmap.height) > Self.limit else {
            contents = bitmap?.surface
            return
        }
        contents = nil
        for y in stride(from: 0, to: bitmap.height, by: Self.piece) {
            for x in stride(from: 0, to: bitmap.width, by: Self.piece) {
                let region = PixelRect(
                    x: x, y: y, width: min(Self.piece, bitmap.width - x), height: min(Self.piece, bitmap.height - y))
                let layer = CALayer()
                layer.contents = bitmap.copy(region)?.surface
                addSublayer(layer)
                let width = CGFloat(bitmap.width), height = CGFloat(bitmap.height)
                pieces.append((layer, CGRect(
                    x: CGFloat(region.x) / width, y: CGFloat(region.y) / height, width: CGFloat(region.width) / width,
                    height: CGFloat(region.height) / height)))
            }
        }
        setNeedsLayout()
    }

    override func layoutSublayers() {
        super.layoutSublayers()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for (layer, place) in pieces {
            layer.frame = CGRect(
                x: place.minX * bounds.width, y: place.minY * bounds.height, width: place.width * bounds.width,
                height: place.height * bounds.height)
        }
        CATransaction.commit()
    }
}
