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
    /// may also be the whole page. `others` are texts that stay as they are, and tell as much about where a column begins.
    public static func alignments(of blocks: [Position], on page: CGRect? = nil, beside others: [CGRect] = []) -> [BlockAlignment] {
        let areas = blocks.map { $0.lines.reduce(CGRect.null) { $0.union($1) } }, containers = blocks.compactMap(\.container)
        let everything = containers.reduce(CGRect.null) { $0.union($1) }
        // Whatever stands in the middle of a page has its own middle there, or above that of all cards.
        let middles = [page?.midX, everything.isNull ? nil : everything.midX].compactMap(\.self)
        let told = blocks.indices.map { index in
            blocks[index].lines.count > 1 ? alignment(of: blocks[index].lines) : evidence(about: index, in: blocks, areas, others)
        }
        return blocks.indices.map { told[$0] ?? guess(about: $0, in: blocks, areas, told, middles) }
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

    /// What the texts above and below a line say about it, or what it stands on. Nil when they say nothing.
    private static func evidence(about index: Int, in blocks: [Position], _ areas: [CGRect], _ others: [CGRect]) -> BlockAlignment? {
        let block = blocks[index], area = areas[index], slack = max(1.5, 0.12 * block.size)
        func votes(_ neighbors: [CGRect]) -> (left: Int, center: Int, right: Int) {
            let near = neighbors.filter { neighbor in
                let distance = max(neighbor.minY - area.maxY, area.minY - neighbor.maxY)
                return distance >= 0 && distance <= farthest * block.size
            }
            func count(_ place: (CGRect) -> CGFloat) -> Int { near.count { abs(place($0) - place(area)) <= slack } }
            return (count(\.minX), count(\.midX), count(\.maxX))
        }
        let isInTheMiddle = isInTheMiddle(block, area)
        let alike = votes(blocks.indices.filter { $0 != index && standAlike(block.container, blocks[$0].container) }.map { areas[$0] })
        if alike.left + alike.center + alike.right > 0 {
            // Texts of about the same length have both in common.
            if alike.center >= alike.right, alike.center > alike.left || (alike.center == alike.left && isInTheMiddle) { return .center }
            return alike.left >= alike.right ? .leading : .trailing
        }
        if isInTheMiddle { return .center }
        // The title of a column stands on something else than what is below it. A single one may only stand there by chance, and so may
        // the icon above a label.
        let all = votes((areas + others).filter { $0.minY >= area.maxY })
        guard block.container != nil, max(all.left, all.right) > max(all.center, 1) else { return nil }
        return all.left >= all.right ? .leading : .trailing
    }

    private static func guess(
        about index: Int, in blocks: [Position], _ areas: [CGRect], _ told: [BlockAlignment?], _ middles: [CGFloat]
    ) -> BlockAlignment {
        let block = blocks[index], area = areas[index], slack = max(1.5, 0.12 * block.size)
        // The chosen one of several stands on something of its own.
        let row = blocks.indices.filter { other in
            other != index && areas[other].minY < area.maxY && areas[other].maxY > area.minY
                && (standAlike(block.container, blocks[other].container) || areNested(block.container, blocks[other].container))
        }
        let isAtAnEdge = areas.enumerated().contains { $0.offset != index && abs($0.element.minX - area.minX) <= slack }
        if block.container == nil, row.isEmpty, !isAtAnEdge, middles.contains(where: { abs($0 - area.midX) <= max(2, 0.15 * block.size) }) { return .center }
        // Several in a row, such as the names of tabs, stay where people have clicked on them, unless they are the titles of columns.
        let isHead = row.contains { standAlike(block.container, blocks[$0].container) && (told[$0] == .leading || told[$0] == .trailing) }
        if !isHead, row.count > 1 || standInSegments(block, [area] + row.filter { standAlike(block.container, blocks[$0].container) }.map { areas[$0] }) {
            return .center
        }
        let before = block.container.map { area.minX - $0.minX } ?? 0, after = block.container.map { $0.maxX - area.maxX } ?? 0
        return block.container != nil && after >= 0 && after < 0.25 * before ? .trailing : .leading
    }

    /// Whether each of several texts in a bar stands in the middle of an equal part of it. Some parts may have an icon.
    private static func standInSegments(_ block: Position, _ texts: [CGRect]) -> Bool {
        guard let bar = block.container, texts.count > 1, bar.height <= 3.2 * block.size else { return false }
        return (2...5).contains { count in
            let width = bar.width / CGFloat(count)
            return texts.allSatisfy { text in
                let place = (text.midX - bar.minX) / width - 0.5
                return abs(place - place.rounded()) * width <= 3
            }
        }
    }

    /// As on a button.
    private static func isInTheMiddle(_ block: Position, _ area: CGRect) -> Bool {
        guard let container = block.container else { return false }
        let before = area.minX - container.minX, after = container.maxX - area.maxX
        return min(before, after) > 0 && abs(before - after) <= min(max(2, 0.03 * container.width), 5)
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
