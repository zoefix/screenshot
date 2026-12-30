import CoreGraphics

/// What was read in one tile, or in several next to each other.
struct Page: Sendable {
    /// A line in the overlap of two pages.
    private struct Half {
        let line: SeenLine
        let isOther: Bool
        /// Whether the edge of its page may have cut it.
        let isCut: Bool
    }

    /// In pixels of the region.
    var area: CGRect
    var lines: [SeenLine]
    /// Where QR codes and bar codes are.
    var codes: [CGRect] = []

    /// Puts together what was read in all tiles, given row by row.
    static func joined(_ rows: [[Page]]) -> [SeenLine] {
        let strips = rows.compactMap { row in
            row.dropFirst().reduce(row.first) { $0?.joined(with: $1, isBelow: false) }
        }
        let whole = strips.dropFirst().reduce(strips.first) { $0?.joined(with: $1, isBelow: true) }
        // A tile may have cut a code that only the next one shows as a whole.
        return whole.map { CodeFinder.texts($0.lines, outside: $0.codes) } ?? []
    }

    /// Adds the next tile. Lines that go on from one to the other become whole, and what both have seen appears once.
    private func joined(with next: Page, isBelow: Bool) -> Page {
        let overlap = area.intersection(next.area), way: Direction = isBelow ? .down : .right
        var others = next.lines.filter { $0.area.intersects(overlap) }
        var whole: [SeenLine] = [], halves: [Half] = []
        for line in lines where line.area.intersects(overlap) {
            let stitches = others.indices.compactMap { index in
                stitch(line, others[index], of: next, isBelow: isBelow).map { (index: index, stitch: $0) }
            }
            if let best = stitches.max(by: { $0.stitch.common < $1.stitch.common }) {
                whole.append(best.stitch.line)
                others.remove(at: best.index)
            } else {
                let room = way.end(of: area) - way.end(of: line.area)
                halves.append(Half(line: line, isOther: false, isCut: 2 * room < line.area.breadth))
            }
        }
        for line in others {
            let room = way.start(of: line.area) - way.start(of: next.area)
            halves.append(Half(line: line, isOther: true, isCut: 2 * room < line.area.breadth))
        }

        // Of two that have seen the same, the one counts that has seen all of it, or else more of it.
        halves.sort { $0.isCut == $1.isCut ? $0.line.area.content > $1.line.area.content : $1.isCut }
        var kept: [Half] = []
        for half in halves {
            let isKnown = whole.contains { $0.area.isMostlyShared(with: half.line.area) }
                || kept.contains { $0.isOther != half.isOther && $0.line.area.isMostlyShared(with: half.line.area) }
            if !isKnown { kept.append(half) }
        }
        let untouched = (lines + next.lines).filter { !$0.area.intersects(overlap) }
        return Page(area: area.union(next.area), lines: untouched + whole + kept.map(\.line), codes: codes + next.codes)
    }

    private func stitch(_ line: SeenLine, _ other: SeenLine, of next: Page, isBelow: Bool) -> Stitch? {
        let way: Direction = isBelow ? .down : .right
        guard way.common(line.area, other.area) > 0 else { return nil }
        if isBelow { return Stitch(line, in: area, other, in: next.area, way) }
        // Arabic and Hebrew begin on the right.
        if (line.text + other.text).isLeftward { return Stitch(other, in: next.area, line, in: area, .left) }
        return Stitch(line, in: area, other, in: next.area, way)
    }
}

extension String {
    /// Whether most of it is written from right to left.
    var isLeftward: Bool {
        let letters = unicodeScalars.filter(\.properties.isAlphabetic)
        let leftward = letters.filter { letter in
            switch letter.value {
            case 0x590...0x8FF, 0xFB1D...0xFDFF, 0xFE70...0xFEFC: true
            default: false
            }
        }
        return 2 * leftward.count > letters.count
    }
}
