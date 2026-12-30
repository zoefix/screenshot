import CoreGraphics

/// Rectangles with the system's continuous corners. The path always has the same elements, so Core Animation can blend
/// between any two of them, square ones included.
public nonisolated enum RoundedPath {
    /// Points of one corner from one edge to the other, in multiples of the radius.
    private static let corner: [(CGFloat, CGFloat)] = [
        (1.528665, 0), (1.088490, 0), (0.868407, 0), (0.631494, 0.074911), (0.372824, 0.169060),
        (0.169060, 0.372824), (0.074911, 0.631494), (0, 0.868407), (0, 1.088490), (0, 1.528665),
    ]

    /// How far the middle of a corner lies inside the rectangle, in both directions.
    public static func cornerInset(of rect: CGRect, radius: CGFloat) -> CGFloat { 0.2915 * fitted(radius, in: rect) }

    private static func fitted(_ radius: CGFloat, in rect: CGRect) -> CGFloat {
        max(0, min(radius, min(rect.width, rect.height) / (2 * corner[0].0)))
    }

    public static func add(_ rect: CGRect, radius: CGFloat, to path: CGMutablePath) {
        let radius = fitted(radius, in: rect)
        func point(_ index: Int, _ origin: CGPoint, _ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: origin.x + corner[index].0 * radius * x, y: origin.y + corner[index].1 * radius * y)
        }
        // Clockwise from the top left. Every other corner runs through its points backwards.
        let corners: [(CGPoint, CGFloat, CGFloat, Bool)] = [
            (CGPoint(x: rect.minX, y: rect.minY), 1, 1, true), (CGPoint(x: rect.maxX, y: rect.minY), -1, 1, false),
            (CGPoint(x: rect.maxX, y: rect.maxY), -1, -1, true), (CGPoint(x: rect.minX, y: rect.maxY), 1, -1, false),
        ]
        for (index, (origin, x, y, reversed)) in corners.enumerated() {
            let order = reversed ? Array((0...9).reversed()) : Array(0...9)
            let points = order.map { point($0, origin, x, y) }
            if index == 0 { path.move(to: points[0]) } else { path.addLine(to: points[0]) }
            for start in [1, 4, 7] { path.addCurve(to: points[start + 2], control1: points[start], control2: points[start + 1]) }
        }
        path.closeSubpath()
    }

    public static func path(_ rect: CGRect, radius: CGFloat, inside outer: CGRect? = nil) -> CGPath {
        let path = CGMutablePath()
        if let outer { path.addRect(outer) }
        add(rect, radius: radius, to: path)
        return path
    }
}
