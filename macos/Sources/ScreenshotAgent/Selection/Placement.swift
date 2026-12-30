import CoreGraphics
import ScreenshotKit

/// Where the things around a selection go. Coordinates belong to one display, y growing down.
nonisolated enum Placement {
    static let margin: CGFloat = 12

    /// Below the area, above it when there is no room, and inside it as a last resort. Never outside of `visible`.
    /// `extra` is the height of what may follow on the far side of the toolbar, and `badge` is what may lie above the area already.
    static func toolbar(
        size: CGSize, extra: CGFloat = 0, around area: CGRect, badge: CGRect = .null, in visible: CGRect, gap: CGFloat = 16
    ) -> CGPoint {
        let limits = visible.insetBy(dx: margin, dy: margin)
        let x = (area.midX - size.width / 2).clamped(limits.minX, limits.maxX - size.width)
        let below = area.maxY + gap
        var above = area.minY - gap - size.height
        if badge.maxY <= area.minY, CGRect(x: x, y: above, width: size.width, height: size.height).insetBy(dx: -8, dy: -8).intersects(badge) {
            above = badge.minY - 8 - size.height
        }
        if below + size.height + extra <= limits.maxY { return CGPoint(x: x, y: below) }
        if above - extra >= limits.minY { return CGPoint(x: x, y: above) }
        return CGPoint(x: x, y: min(area.maxY, limits.maxY) - size.height - (area.maxY > limits.maxY ? 0 : gap))
    }

    /// Above the right end of the area, or just inside of it when the area touches the top.
    static func badge(size: CGSize, around area: CGRect, in visible: CGRect, gap: CGFloat = 10) -> CGPoint {
        let limits = visible.insetBy(dx: margin / 2, dy: margin / 2)
        let x = (area.maxX - size.width).clamped(limits.minX, limits.maxX - size.width)
        let above = area.minY - gap - size.height
        return CGPoint(x: x, y: above >= limits.minY ? above : max(area.minY, limits.minY) + gap)
    }

    /// Right of the area, left of it, below or above it, wherever there is room first, so that the area stays in sight.
    static func beside(_ area: CGRect, size: CGSize, in visible: CGRect, gap: CGFloat = 10) -> CGPoint {
        let limits = visible.insetBy(dx: margin, dy: margin), right = area.maxX + gap, left = area.minX - gap - size.width
        let isBeside = right + size.width <= limits.maxX || left >= limits.minX
        let x = !isBeside ? area.minX : right + size.width <= limits.maxX ? right : left
        let below = area.maxY + gap, above = area.minY - gap - size.height
        let y = isBeside ? area.minY - margin : below + size.height <= limits.maxY ? below : above
        // The area itself may lie outside.
        return CGPoint(x: x.clamped(limits.minX, limits.maxX - size.width), y: y.clamped(limits.minY, limits.maxY - size.height))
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
