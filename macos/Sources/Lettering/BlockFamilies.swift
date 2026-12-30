import CoreGraphics

/// Blocks that look alike and belong together: the entries of a menu, the cells of a table, the titles of cards. No measurement is
/// exact, but a page on which such neighbors differ just a little looks restless.
public enum BlockFamilies {
    /// Gives each of them the size, the weight and the edges that most of its relatives have. Returns a number for each, which is the
    /// same for all of a family.
    public static func unite(_ blocks: inout [MeasuredBlock]) -> [Int] {
        let measured = blocks
        for (index, own) in measured.enumerated() {
            let relatives = measured.filter { areRelated(own, $0) }, near = 0.12 * own.style.size + 0.5
            blocks[index].style.size = mostCommon(relatives.map(\.style.size))
            blocks[index].style.weight = usual(relatives.map(\.style.weight))
            let begins = relatives.filter { isColumn(own, $0) }.map(\.area.minX).filter { abs($0 - own.area.minX) <= near }
            blocks[index].area.origin.x = middle(of: begins)
            blocks[index].area.size.width += own.area.minX - blocks[index].area.minX
            let middles = relatives.filter { isRow(own, $0) }.map(\.middle).filter { abs($0 - own.middle) <= near }
            blocks[index].middle = middle(of: middles)
        }

        var families = Array(blocks.indices)
        func head(of index: Int) -> Int {
            var index = index
            while families[index] != index { index = families[index] }
            return index
        }
        for index in blocks.indices {
            for other in 0..<index where blocks[index].style.size == blocks[other].style.size
                && blocks[index].style.weight == blocks[other].style.weight && areRelated(measured[index], measured[other]) {
                let (one, another) = (head(of: index), head(of: other))
                families[max(one, another)] = min(one, another)
            }
        }
        return blocks.indices.map(head(of:))
    }

    /// A block is its own relative.
    private static func areRelated(_ one: MeasuredBlock, _ other: MeasuredBlock) -> Bool {
        let (style, another) = (one.style, other.style)
        guard max(style.size, another.size) <= 1.09 * min(style.size, another.size), abs(style.weight - another.weight) <= 130,
              style.isMonospaced == another.isMonospaced, one.isVertical == other.isVertical, BlockStyle.isAlike(style.color, another.color)
        else { return false }
        return isRow(one, other) || isColumn(one, other)
    }

    private static func isRow(_ one: MeasuredBlock, _ other: MeasuredBlock) -> Bool {
        let common = min(one.area.maxY, other.area.maxY) - max(one.area.minY, other.area.minY)
        return 2 * common > min(one.area.height, other.area.height)
    }

    private static func isColumn(_ one: MeasuredBlock, _ other: MeasuredBlock) -> Bool {
        let slack = 0.2 * one.style.size + 1, (area, neighbor) = (one.area, other.area)
        return abs(area.minX - neighbor.minX) <= slack || abs(area.midX - neighbor.midX) <= slack || abs(area.maxX - neighbor.maxX) <= slack
    }

    /// Of several that are there equally often, the one in the middle.
    static func mostCommon(_ values: [CGFloat]) -> CGFloat {
        let sorted = values.sorted(), middle = sorted[sorted.count / 2]
        var best = middle, most = 0, start = 0
        while start < sorted.count {
            let end = sorted[start...].firstIndex(where: { $0 != sorted[start] }) ?? sorted.count
            if end - start > most || (end - start == most && abs(sorted[start] - middle) < abs(best - middle)) {
                (best, most) = (sorted[start], end - start)
            }
            start = end
        }
        return best
    }

    /// The weight that designers would have chosen.
    private static func usual(_ weights: [CGFloat]) -> CGFloat {
        let weight = middle(of: weights)
        let known: [CGFloat] = [400, 500, 600, 700]
        return known.min { abs($0 - weight) < abs($1 - weight) } ?? weight
    }

    private static func middle(of values: [CGFloat]) -> CGFloat {
        let sorted = values.sorted()
        return sorted[sorted.count / 2]
    }
}
