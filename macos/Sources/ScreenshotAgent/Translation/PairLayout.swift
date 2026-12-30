import CoreGraphics
import ScreenshotKit

/// Where the original and its translation go when both are in sight: next to each other or one above the other, whichever
/// shows them larger, and as close as possible to where the translation is already. In desktop points.
nonisolated struct PairLayout: Equatable {
    /// For the title above a picture.
    static let titleHeight: CGFloat = 30
    /// For a shadow around a picture.
    static let air: CGFloat = 60
    /// For the bar below a picture, with its caption.
    static let barRoom: CGFloat = 104
    private static let gap: CGFloat = 32
    private static let rowGap: CGFloat = 18
    private static let margin: CGFloat = 24

    private(set) var original: CGRect
    private(set) var translation: CGRect

    /// `size` is that of the picture, which never gets larger than that. `place` is where it is now.
    init(size: CGSize, from place: CGRect, on free: CGRect) {
        let room = CGRect(
            x: free.minX + Self.margin, y: free.minY + Self.margin / 2, width: free.width - 2 * Self.margin,
            height: free.height - Self.margin / 2 - Self.barRoom)
        let title = Self.titleHeight
        let beside = min((room.width - Self.gap) / 2 / size.width, (room.height - title) / size.height, 1)
        let below = min(room.width / size.width, (room.height - Self.rowGap - 2 * title) / 2 / size.height, 1)
        let isStacked = below > beside, factor = max(beside, below, 0.02)
        let card = CGSize(width: size.width * factor, height: size.height * factor)
        let whole = isStacked ? CGSize(width: card.width, height: 2 * (card.height + title) + Self.rowGap)
            : CGSize(width: 2 * card.width + Self.gap, height: card.height + title)

        // The translation would like to stay in its place, with the original left of it or above it.
        let wanted = CGPoint(x: place.midX - card.width / 2, y: place.midY - card.height / 2)
        let corner = CGPoint(
            x: (isStacked ? wanted.x : wanted.x - card.width - Self.gap).clamped(room.minX, room.maxX - whole.width).rounded(),
            y: (wanted.y + card.height - whole.height).clamped(room.minY, room.maxY - whole.height).rounded())
        original = CGRect(origin: CGPoint(x: corner.x, y: corner.y + title), size: card)
        translation = isStacked ? original.offsetBy(dx: 0, dy: card.height + Self.rowGap + title)
            : original.offsetBy(dx: card.width + Self.gap, dy: 0)
    }

    /// The user has moved both.
    func moved(by shift: CGVector) -> PairLayout {
        var layout = self
        layout.original = original.offsetBy(dx: shift.dx, dy: shift.dy)
        layout.translation = translation.offsetBy(dx: shift.dx, dy: shift.dy)
        return layout
    }

    /// Both pictures with their titles.
    var frame: CGRect {
        let both = original.union(translation)
        return CGRect(x: both.minX, y: both.minY - Self.titleHeight, width: both.width, height: both.height + Self.titleHeight)
    }
}
