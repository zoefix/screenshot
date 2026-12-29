import CoreGraphics

/// The way on which a line goes on from one tile to the next. The same rules hold for all of them.
enum Direction: Sendable {
    case right, left, down

    /// Where a box begins on this way.
    func start(of box: CGRect) -> CGFloat {
        switch self {
        case .right: box.minX
        case .left: -box.maxX
        case .down: box.minY
        }
    }

    func end(of box: CGRect) -> CGFloat {
        switch self {
        case .right: box.maxX
        case .left: -box.minX
        case .down: box.maxY
        }
    }

    func middle(of box: CGRect) -> CGFloat { (start(of: box) + end(of: box)) / 2 }

    /// How high a line is, or how wide when it runs down.
    func breadth(of box: CGRect) -> CGFloat { self == .down ? box.width : box.height }

    /// How much of their breadth two lines have in common. Negative when they are beside each other.
    func common(_ box: CGRect, _ other: CGRect) -> CGFloat {
        self == .down
            ? min(box.maxX, other.maxX) - max(box.minX, other.minX)
            : min(box.maxY, other.maxY) - max(box.minY, other.minY)
    }
}
