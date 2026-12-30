import CoreGraphics

/// Where a translation goes, and how far it may reach. In points, y growing down.
public struct BlockPlace: Sendable, Equatable {
    /// Where the original is.
    public var area: CGRect
    /// Nothing is in the way in all of this.
    public var room: CGRect
    /// How far down the lines may go for as long as they are no wider than the original.
    public var depth: CGFloat
    /// The middle of the first line of the original, or of the first column when it runs down. That of all lines when they are to be
    /// half way between two edges.
    public var middle: CGFloat
    /// The original is half way between the upper and the lower edge of what it stands on, as on a button, and the lines of the
    /// translation will be as well. Any other text begins at the top.
    public var isCentered: Bool
    /// The original runs down, in columns from right to left.
    public var isVertical: Bool

    public init(area: CGRect, room: CGRect, depth: CGFloat, middle: CGFloat, isCentered: Bool = false, isVertical: Bool = false) {
        self.area = area
        self.room = room
        self.depth = depth
        self.middle = middle
        self.isCentered = isCentered
        self.isVertical = isVertical
    }
}

/// How far the translation of a block may reach: translations are often longer than what they replace.
public enum BlockRoom {
    /// A block and what is around it.
    public struct Site: Sendable {
        public var area: CGRect
        /// What the block stands on: a button, a card, a cell.
        public var container: CGRect?
        /// Up to where there is nothing but background to the left, to the right and below, as far as that is known.
        public var clearing: CGRect?
        public var alignment: BlockAlignment
        public var middle: CGFloat
        /// It stays as it is, so it does not need any room but its own.
        public var isKept: Bool
        public var isVertical: Bool

        public init(
            area: CGRect, container: CGRect? = nil, clearing: CGRect? = nil, alignment: BlockAlignment = .leading, middle: CGFloat? = nil,
            isKept: Bool = false, isVertical: Bool = false
        ) {
            self.area = area
            self.container = container
            self.clearing = clearing
            self.alignment = alignment
            self.middle = middle ?? area.midY
            self.isKept = isKept
            self.isVertical = isVertical
        }
    }

    /// What stays free between a block and the next one, in points.
    private static let gap: CGFloat = 6
    /// What stays free up to the edge of a container: beside a text that begins at one side of it, beside one in the middle, and
    /// above and below.
    private static let margin: CGFloat = 16, innerMargin: CGFloat = 8, lowMargin: CGFloat = 3

    /// Nothing reaches out of its container, over another block or beyond `bounds`. The place of the original belongs to its
    /// translation in any case.
    public static func places(for sites: [Site], in bounds: CGRect) -> [BlockPlace] {
        let spans = sites.indices.map { span(of: $0, in: sites, bounds) }
        return sites.indices.map { index in
            let site = sites[index], area = site.area, span = spans[index], container = site.container?.intersection(bounds) ?? bounds
            var wide = bottom(of: container, below: area), narrow = wide, isAlone = site.container != nil
            for (other, neighbor) in sites.enumerated() where other != index {
                let isBeside = neighbor.area.minY < area.maxY && neighbor.area.maxY > area.minY
                if !isBeside, container.contains(CGPoint(x: neighbor.area.midX, y: neighbor.area.midY)) { isAlone = false }
                guard neighbor.area.minY >= area.maxY - 1 else { continue }
                // The one below may become wider as well.
                let limit = neighbor.area.minY - gap / 2, reach = spans[other]
                if reach.lowerBound < span.upperBound, reach.upperBound > span.lowerBound { wide = min(wide, limit) }
                if reach.lowerBound < area.maxX, reach.upperBound > area.minX { narrow = min(narrow, limit) }
            }
            if let clearing = site.clearing { (wide, narrow) = (min(wide, clearing.maxY), min(narrow, clearing.maxY)) }
            let above = area.minY - container.minY, below = container.maxY - area.maxY
            // Several lines in a speech bubble begin at its top, whether there will be more of them or fewer.
            let isSingle = site.isVertical || area.maxY - site.middle <= 2 * max(site.middle - area.minY, 1)
            let isCentered = isAlone && (isSingle || site.alignment == .center) && min(above, below) >= 0
                && abs(above - below) <= max(2.5, 0.06 * container.height)
            if isCentered { (wide, narrow) = (container.maxY - min(lowMargin, below), container.maxY - min(lowMargin, below)) }
            let top = isCentered ? container.minY + min(lowMargin, above) : area.minY
            let room = CGRect(
                x: span.lowerBound, y: top, width: span.upperBound - span.lowerBound, height: max(wide, area.maxY) - top)
            return BlockPlace(
                area: area, room: room, depth: max(narrow, area.maxY), middle: isCentered && !isSingle ? area.midY : site.middle, isCentered: isCentered,
                isVertical: site.isVertical)
        }
    }

    /// The same air as above the text, but not too much of it.
    private static func bottom(of container: CGRect, below area: CGRect) -> CGFloat {
        container.maxY - min(max(area.minY - container.minY, 0), 10)
    }

    /// From where to where the lines of a block may go.
    private static func span(of index: Int, in sites: [Site], _ bounds: CGRect) -> ClosedRange<CGFloat> {
        let site = sites[index], area = site.area, container = site.container?.intersection(bounds) ?? bounds
        let before = max(area.minX - container.minX, 0), after = max(container.maxX - area.maxX, 0)
        // The same air on the other side as on the one where the text begins.
        let air = site.alignment == .center && site.container != nil ? innerMargin : min(max(min(before, after), 0), margin)
        var left = container.minX + min(air, before), right = container.maxX - min(air, after)
        if let clearing = site.clearing { (left, right) = (max(left, clearing.minX), min(right, clearing.maxX)) }
        for (other, neighbor) in sites.enumerated() where other != index {
            guard neighbor.area.minY < area.maxY, neighbor.area.maxY > area.minY else { continue }
            // Both may want to have what is between them.
            if neighbor.area.minX >= area.maxX - 1 {
                let between = neighbor.area.minX - area.maxX - gap, isShared = !neighbor.isKept && neighbor.alignment != .leading
                right = min(right, area.maxX + (isShared && site.alignment != .trailing ? between / 2 : between))
            } else if neighbor.area.maxX <= area.minX + 1 {
                let between = area.minX - neighbor.area.maxX - gap, isShared = !neighbor.isKept && neighbor.alignment != .trailing
                left = max(left, area.minX - (isShared && site.alignment != .leading ? between / 2 : between))
            }
        }
        (left, right) = (min(left, area.minX), max(right, area.maxX))
        switch site.alignment {
        case .leading: return area.minX...right
        case .trailing: return left...area.maxX
        case .center:
            // Stays in the middle, so the nearer side decides.
            let half = max(min(area.midX - left, right - area.midX), area.width / 2)
            return area.midX - half...area.midX + half
        }
    }
}
