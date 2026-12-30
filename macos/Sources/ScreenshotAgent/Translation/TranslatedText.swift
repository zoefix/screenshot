import CoreGraphics
import Foundation
import ScreenshotKit

/// All translations as one text, the way somebody would type them.
nonisolated enum TranslatedText {
    /// Compared with the height of a line: with more air than that between two blocks, something new begins.
    private static let air: CGFloat = 0.8

    /// `blocks` are in the order people read them, each with the words that are shown for it.
    static func joined(_ blocks: [(block: PageBlock, words: String)]) -> String {
        var text = "", last: PageBlock?
        for (block, words) in blocks {
            let words = words.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !words.isEmpty else { continue }
            if let last { text += separator(between: last, and: block) }
            text += words
            last = block
        }
        return text
    }

    private static func separator(between last: PageBlock, and next: PageBlock) -> String {
        if last.kind == .cell, next.kind == .cell, isSameRow(last.area, next.area) { return "\t" }
        // Whatever begins further up is in another column.
        let distance = next.area.minY - last.area.maxY, isElsewhere = next.area.maxY <= last.area.minY
        return isElsewhere || distance > air * min(lineHeight(of: last), lineHeight(of: next)) ? "\n\n" : "\n"
    }

    private static func isSameRow(_ area: CGRect, _ other: CGRect) -> Bool {
        let shared = min(area.maxY, other.maxY) - max(area.minY, other.minY)
        return 2 * shared > min(area.height, other.height)
    }

    private static func lineHeight(of block: PageBlock) -> CGFloat {
        block.lines.map { min($0.width, $0.height) }.max() ?? block.area.height
    }
}
