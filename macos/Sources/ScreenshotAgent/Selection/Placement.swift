import CoreGraphics
import ScreenshotKit

/// Where the things around a selection go. Coordinates belong to one display, y growing down.
nonisolated enum Placement {
    static let margin: CGFloat = 12

    /// Below the area, above it when there is no room, and inside it as a last resort. Never outside of `visible`.
    /// `extra` is the height of what may follow on the far side of the toolbar.
    static func toolbar(size: CGSize, extra: CGFloat = 0, around area: CGRect, in visible: CGRect, gap: CGFloat = 20) -> CGPoint {
        let limits = visible.insetBy(dx: margin, dy: margin)
        let x = (area.midX - size.width / 2).clamped(limits.minX, limits.maxX - size.width)
        let below = area.maxY + gap, above = area.minY - gap - size.height
        if below + size.height + extra <= limits.maxY { return CGPoint(x: x, y: below) }
        if above - extra >= limits.minY { return CGPoint(x: x, y: above) }
        return CGPoint(x: x, y: min(area.maxY, limits.maxY) - size.height - (area.maxY > limits.maxY ? 0 : gap))
    }

    /// Above the right end of the area, or just inside of it when the area touches the top.
    static func badge(size: CGSize, around area: CGRect, in visible: CGRect, gap: CGFloat = 11) -> CGPoint {
        let limits = visible.insetBy(dx: margin / 2, dy: margin / 2)
        let x = (area.maxX - size.width).clamped(limits.minX, limits.maxX - size.width)
        let above = area.minY - gap - size.height
        return CGPoint(x: x, y: above >= limits.minY ? above : max(area.minY, limits.minY) + gap)
    }

    /// Next to the pointer, on the side with room.
    static func loupe(size: CGSize, at point: CGPoint, in visible: CGRect, distance: CGFloat = 22) -> CGPoint {
        let x = point.x + distance + size.width <= visible.maxX - margin ? point.x + distance : point.x - distance - size.width
        let y = point.y + distance + size.height <= visible.maxY - margin ? point.y + distance : point.y - distance - size.height
        return CGPoint(
            x: x.clamped(visible.minX + margin, visible.maxX - margin - size.width),
            y: y.clamped(visible.minY + margin, visible.maxY - margin - size.height))
    }
}
