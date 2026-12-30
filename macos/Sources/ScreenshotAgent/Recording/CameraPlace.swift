import CoreGraphics
import ScreenshotKit

/// Where the window of the camera is and how large. Coordinates are those of the desktop, y growing down.
nonisolated struct CameraPlace: Equatable {
    /// The diameter in points.
    static let sizes: ClosedRange<CGFloat> = 80...400
    private static let usualMargin: CGFloat = 24
    /// From this distance an edge pulls the window to its place.
    private static let pull: CGFloat = 44

    let area: CGRect
    private(set) var size: CGFloat
    private(set) var origin: CGPoint

    /// Next to the edges of a corner, as large as was asked for or as there is room.
    init(in area: CGRect, size: CGFloat, corner: CameraCorner) {
        self.area = area
        self.size = Self.fitting(size, in: area)
        origin = .zero
        rest(in: corner)
    }

    var frame: CGRect { CGRect(origin: origin, size: CGSize(width: size, height: size)) }

    /// The corner that is the nearest.
    var corner: CameraCorner {
        switch (frame.midX < area.midX, frame.midY < area.midY) {
        case (true, true): .topLeft
        case (false, true): .topRight
        case (true, false): .bottomLeft
        case (false, false): .bottomRight
        }
    }

    mutating func rest(in corner: CameraCorner) {
        let places = resting
        origin = CGPoint(
            x: corner == .topLeft || corner == .bottomLeft ? places.x.lowerBound : places.x.upperBound,
            y: corner == .topLeft || corner == .topRight ? places.y.lowerBound : places.y.upperBound)
    }

    /// Follows the pointer, but never leaves the area.
    mutating func move(to point: CGPoint) {
        origin = CGPoint(x: point.x.clamped(area.minX, area.maxX - size), y: point.y.clamped(area.minY, area.maxY - size))
    }

    /// Where it comes to rest when it is let go: next to an edge or in a corner if one is near, otherwise where it is.
    var settled: CameraPlace {
        func settle(_ value: CGFloat, _ places: ClosedRange<CGFloat>) -> CGFloat {
            let nearest = abs(value - places.lowerBound) <= abs(value - places.upperBound) ? places.lowerBound : places.upperBound
            return abs(value - nearest) <= Self.pull ? nearest : value
        }
        var place = self
        place.origin = CGPoint(x: settle(origin.x, resting.x), y: settle(origin.y, resting.y))
        return place
    }

    /// Grows and shrinks where it is. Next to an edge it stays there.
    mutating func resize(to wanted: CGFloat) {
        let before = self
        size = Self.fitting(wanted, in: area)
        func place(_ value: CGFloat, _ old: ClosedRange<CGFloat>, _ new: ClosedRange<CGFloat>) -> CGFloat {
            if abs(value - old.lowerBound) < 1 { return new.lowerBound }
            if abs(value - old.upperBound) < 1 { return new.upperBound }
            return value + (before.size - size) / 2
        }
        move(to: CGPoint(x: place(origin.x, before.resting.x, resting.x), y: place(origin.y, before.resting.y, resting.y)))
    }

    /// The outermost places at which it may rest.
    private var resting: (x: ClosedRange<CGFloat>, y: ClosedRange<CGFloat>) {
        let margin = Self.margin(in: area)
        func places(_ start: CGFloat, _ end: CGFloat) -> ClosedRange<CGFloat> { start + margin...max(end - margin - size, start + margin) }
        return (places(area.minX, area.maxX), places(area.minY, area.maxY))
    }

    /// Small areas have small margins, or nothing would be left of them.
    private static func margin(in area: CGRect) -> CGFloat { min(usualMargin, (min(area.width, area.height) * 0.08).rounded()) }

    private static func fitting(_ size: CGFloat, in area: CGRect) -> CGFloat {
        let largest = max(min(area.width, area.height) - 2 * margin(in: area), 16)
        return size.clamped(min(sizes.lowerBound, largest), min(sizes.upperBound, largest)).rounded()
    }
}
