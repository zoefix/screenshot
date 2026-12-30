import CoreGraphics
import ScreenshotCore
import ScreenshotKit

nonisolated extension MarkPoint {
    public init(_ point: CGPoint) { self.init(x: point.x, y: point.y) }
    public var cgPoint: CGPoint { CGPoint(x: x, y: y) }
}

nonisolated extension MarkArea {
    public init(_ rect: CGRect) { self.init(x: rect.minX, y: rect.minY, width: rect.width, height: rect.height) }
    public var rect: CGRect { CGRect(x: x, y: y, width: width, height: height) }
}

nonisolated extension MarkPath {
    var cgPath: CGPath {
        let path = CGMutablePath()
        for step in steps {
            switch step {
            case .move(let to): path.move(to: to.cgPoint)
            case .line(let to): path.addLine(to: to.cgPoint)
            case .curve(let control1, let control2, let to):
                path.addCurve(to: to.cgPoint, control1: control1.cgPoint, control2: control2.cgPoint)
            case .close: path.closeSubpath()
            }
        }
        return path
    }
}

nonisolated extension CGColor {
    /// `hex` is 0xRRGGBB in sRGB.
    static func mark(_ hex: UInt32, opacity: Double = 1) -> CGColor {
        CGColor(
            srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255,
            alpha: opacity)
    }
}

/// The shadow under marks, the same on screen and in the finished image.
nonisolated enum MarkShadow {
    static let sigma: CGFloat = 2.5
    static let offset: CGFloat = 1.5
    static let opacity: CGFloat = 0.28
}

/// An image under the marks and where it lies in their coordinates.
public nonisolated struct MarkBackground: Sendable {
    public var bitmap: Bitmap
    /// The top left corner of the bitmap in the coordinates of the document.
    public var origin: CGPoint
    /// Pixels per point of the document.
    public var scale: CGFloat

    public init(bitmap: Bitmap, origin: CGPoint, scale: CGFloat) {
        self.bitmap = bitmap
        self.origin = origin
        self.scale = scale
    }

    var frame: CGRect {
        CGRect(x: origin.x, y: origin.y, width: CGFloat(bitmap.width) / scale, height: CGFloat(bitmap.height) / scale)
    }

    /// All pixels an area touches, or nil when it lies outside.
    func pixels(of area: CGRect) -> PixelRect? {
        let left = max(0, Int(((area.minX - origin.x) * scale + 0.001).rounded(.down)))
        let top = max(0, Int(((area.minY - origin.y) * scale + 0.001).rounded(.down)))
        let right = min(bitmap.width, Int(((area.maxX - origin.x) * scale - 0.001).rounded(.up)))
        let bottom = min(bitmap.height, Int(((area.maxY - origin.y) * scale - 0.001).rounded(.up)))
        guard right > left, bottom > top else { return nil }
        return PixelRect(x: left, y: top, width: right - left, height: bottom - top)
    }

    func area(of pixels: PixelRect) -> CGRect {
        CGRect(
            x: origin.x + CGFloat(pixels.x) / scale, y: origin.y + CGFloat(pixels.y) / scale, width: CGFloat(pixels.width) / scale,
            height: CGFloat(pixels.height) / scale)
    }
}
