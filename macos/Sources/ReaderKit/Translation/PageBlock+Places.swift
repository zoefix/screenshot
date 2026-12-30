import CoreGraphics
import ScreenshotCore
import ScreenshotKit

extension PageBlock {
    /// The core measures Chinese, Japanese and Korean in another way. A few of their characters decide how high a line is.
    var isDense: Bool {
        let dense = text.count(where: \.isDense)
        return dense > 0 && 4 * dense >= text.count(where: \.isLetter)
    }

    /// Its lines run down.
    var isVertical: Bool {
        text.count > 2 && isDense && 2 * lines.count { $0.height > 1.5 * $0.width } > lines.count
    }
}

extension CGRect {
    init(_ rect: PixelRect) { self.init(x: rect.x, y: rect.y, width: rect.width, height: rect.height) }

    /// From pixels to points.
    func points(_ scale: CGFloat) -> CGRect { CGRect(x: minX / scale, y: minY / scale, width: width / scale, height: height / scale) }

    /// From points to pixels.
    func pixels(_ scale: CGFloat) -> CGRect { points(1 / scale) }
}

extension PixelRect {
    /// All pixels that a box touches, as far as they are inside of a picture. Without any there is no width or no height.
    init(around box: CGRect, in bounds: CGRect) {
        let part = box.intersection(bounds).integral.intersection(bounds)
        guard !part.isNull else {
            self.init(x: 0, y: 0, width: 0, height: 0)
            return
        }
        self.init(x: Int(part.minX), y: Int(part.minY), width: Int(part.width), height: Int(part.height))
    }

    var right: Int { x + width }
    var bottom: Int { y + height }
    var isEmpty: Bool { width <= 0 || height <= 0 }
}
