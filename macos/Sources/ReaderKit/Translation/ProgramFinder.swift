import CoreGraphics
import ScreenshotCore

/// Finds the lines of programs. "return" is a word of English as well, so the lines around it have to tell.
enum ProgramFinder {
    struct Line {
        let text: String
        let area: CGRect
    }

    /// Compared with the height of a line: how far the next one may be, with an empty one between them, and how far it may be indented.
    private static let farthest: CGFloat = 3.4, widest: CGFloat = 14
    /// More lines than on any screen, and so few that comparing them takes no time.
    private static let most = 2_000

    /// How much of the beginning of each line is code, in UTF-16 units.
    static func code(in lines: [Line]) -> [Int] {
        var result = [Int](repeating: 0, count: lines.count)
        for group in groups(of: lines.prefix(most)) where group.count > 1 {
            for (index, length) in zip(group, codeLengths(lines: group.map { lines[$0].text })) { result[index] = Int(length) }
        }
        return result
    }

    /// Lines that are near each other and about as high, from top to bottom.
    private static func groups(of lines: ArraySlice<Line>) -> [[Int]] {
        let order = lines.indices.sorted { lines[$0].area.midY < lines[$1].area.midY }
        var groups: [[Int]] = [], group = [Int](repeating: -1, count: lines.count)
        for (place, index) in order.enumerated() {
            let area = lines[index].area
            let near = order[..<place].reversed().prefix { area.midY - lines[$0].area.midY <= farthest * max(area.height, lines[$0].area.height) }.filter { other in
                let before = lines[other].area
                return max(before.height, area.height) <= 1.7 * min(before.height, area.height) && abs(before.minX - area.minX) <= widest * area.height
            }
            guard let first = near.first.map({ group[$0] }) else {
                group[index] = groups.count
                groups.append([index])
                continue
            }
            group[index] = first
            groups[first].append(index)
            // It may be what two groups have in common.
            for other in Set(near.map { group[$0] }) where other != first {
                for member in groups[other] { group[member] = first }
                groups[first] = (groups[first] + groups[other]).sorted { lines[$0].area.midY < lines[$1].area.midY }
                groups[other] = []
            }
        }
        return groups
    }
}
