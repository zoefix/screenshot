import CoreGraphics

/// Where the lines of a block begin, end or balance.
public enum BlockAlignment: Sendable, Equatable { case leading, center, trailing }

extension BlockAlignment {
    /// A block among the others of its page, in points.
    public struct Position: Sendable {
        /// Around the letters of each line.
        public var lines: [CGRect]
        /// What it stands on: a button, a card, a cell.
        public var container: CGRect?
        /// The font size.
        public var size: CGFloat

        public init(lines: [CGRect], container: CGRect?, size: CGFloat) {
            self.lines = lines
            self.container = container
            self.size = size
        }
    }

    /// Further away than this many lines nothing belongs together.
    private static let farthest: CGFloat = 8

    /// Several lines tell by themselves. A single one is compared with what is above and below it, and with what it stands on. That
    /// may also be the whole page.
    public static func alignments(of blocks: [Position], on page: CGRect? = nil) -> [BlockAlignment] {
        let areas = blocks.map { $0.lines.reduce(CGRect.null) { $0.union($1) } }, containers = blocks.compactMap(\.container)
        let everything = containers.reduce(CGRect.null) { $0.union($1) }
        // Whatever stands in the middle of a page has its own middle there, or above that of all cards.
        let middles = [page?.midX, everything.isNull ? nil : everything.midX].compactMap(\.self)
        return blocks.indices.map { index in
            if blocks[index].lines.count > 1 { return alignment(of: blocks[index].lines) }
            return alignment(ofLine: index, in: blocks, areas, middles)
        }
    }

    static func alignment(of lines: [CGRect]) -> BlockAlignment {
        func spread(_ edge: (CGRect) -> CGFloat) -> CGFloat {
            let places = lines.map(edge)
            return (places.max() ?? 0) - (places.min() ?? 0)
        }
        let left = spread(\.minX), center = spread(\.midX), right = spread(\.maxX), slack = max(1.5, 0.02 * (lines.map(\.width).max() ?? 0))
        if left <= slack || left <= min(center, right) { return .leading }
        return center <= right ? .center : .trailing
    }

    private static func alignment(ofLine index: Int, in blocks: [Position], _ areas: [CGRect], _ middles: [CGFloat]) -> BlockAlignment {
        let block = blocks[index], area = areas[index], slack = max(1.5, 0.12 * block.size)
        var left = 0, center = 0, right = 0, row = 1
        for (other, neighbor) in areas.enumerated() where other != index {
            let isAlike = standAlike(block.container, blocks[other].container)
            if neighbor.minY < area.maxY, neighbor.maxY > area.minY {
                // The chosen one of several stands on something of its own.
                row += isAlike || areNested(block.container, blocks[other].container) ? 1 : 0
                continue
            }
            guard isAlike, max(neighbor.minY - area.maxY, area.minY - neighbor.maxY) <= farthest * block.size else { continue }
            left += abs(neighbor.minX - area.minX) <= slack ? 1 : 0
            center += abs(neighbor.midX - area.midX) <= slack ? 1 : 0
            right += abs(neighbor.maxX - area.maxX) <= slack ? 1 : 0
        }

        let before = block.container.map { area.minX - $0.minX } ?? 0, after = block.container.map { $0.maxX - area.maxX } ?? 0
        let isInTheMiddle = min(before, after) > 0 && abs(before - after) <= min(max(2, 0.03 * (before + area.width + after)), 5)
        if left + center + right > 0 {
            // Texts of about the same length have both in common.
            if center >= right, center > left || (center == left && isInTheMiddle) { return .center }
            return left >= right ? .leading : .trailing
        }
        if isInTheMiddle { return .center }
        let isAtAnEdge = areas.enumerated().contains { $0.offset != index && abs($0.element.minX - area.minX) <= slack }
        if block.container == nil, row == 1, !isAtAnEdge, middles.contains(where: { abs($0 - area.midX) <= max(2, 0.15 * block.size) }) { return .center }
        // Several in a row, such as the names of tabs, stay where people have clicked on them.
        if row > 2 { return .center }
        return block.container != nil && after >= 0 && after < 0.25 * before ? .trailing : .leading
    }

    private static func areNested(_ one: CGRect?, _ other: CGRect?) -> Bool {
        guard let one, let other else { return false }
        return one.insetBy(dx: -1, dy: -1).contains(other) || other.insetBy(dx: -1, dy: -1).contains(one)
    }

    /// Whether two blocks stand on the same thing, or on two that are as wide and above each other, such as the rows of a list.
    private static func standAlike(_ one: CGRect?, _ other: CGRect?) -> Bool {
        guard let one, let other else { return one == nil && other == nil }
        return abs(one.minX - other.minX) <= 2 && abs(one.maxX - other.maxX) <= 2
    }
}
