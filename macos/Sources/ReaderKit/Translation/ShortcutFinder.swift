import CoreGraphics

/// Finds the shortcuts beside the commands of a menu. The models of macOS do not know the signs for the keys and take ⌘O for НО or
/// ⇧⌘Z for ↑みZ. Nobody may put a translation of that in the place of what was right.
enum ShortcutFinder {
    private static let modifiers = "⌘⇧⌥⌃⎋⏎↩⌫⌦⇥⇪␣", signs = "⌘⇧⌥⌃^↑↥→⬆°˄⌤"
    /// No shortcut that has been read has more letters.
    private static let longest = 5

    /// The numbers of the pieces that are shortcuts. In a column of them, it is enough when one can be told.
    static func shortcuts(in pieces: [Piece]) -> Set<Int> {
        let candidates = pieces.indices.filter { pieces[$0].lines.count == 1 && isShort(pieces[$0].text) && isBesideText($0, in: pieces) }
        let sure = candidates.filter { isShortcut(pieces[$0].text) }
        return Set(candidates.filter { index in
            let area = pieces[index].area
            return sure.contains { abs(pieces[$0].area.maxX - area.maxX) <= 0.6 * max(area.height, pieces[$0].area.height) }
        })
    }

    private static func isShort(_ text: String) -> Bool { (1...longest).contains(text.count) && !text.contains(where: \.isWhitespace) }

    /// Whether it is the last one in its row, away from the text in front of it.
    private static func isBesideText(_ index: Int, in pieces: [Piece]) -> Bool {
        let area = pieces[index].area
        func isLevel(_ other: CGRect) -> Bool { min(other.maxY, area.maxY) - max(other.minY, area.minY) > 0.5 * min(other.height, area.height) }
        return pieces.indices.contains { other in
            other != index && !pieces[other].isKept && isLevel(pieces[other].area) && pieces[other].area.maxX + 0.8 * area.height <= area.minX
        }
    }

    /// Whether nothing else could look like this: a sign for a key, Latin and other letters next to each other, or capitals without
    /// a vowel.
    static func isShortcut(_ text: String) -> Bool {
        guard isShort(text), let first = text.first, let last = text.last else { return false }
        if text.contains(where: modifiers.contains) { return true }
        let letters = text.drop(while: signs.contains), isKey = last.isASCII && (last.isUppercase || last.isNumber || last.isPunctuation)
        if letters.count < text.count { return isKey && letters.count < 4 }
        let latin = text.filter { $0.isASCII && $0.isUppercase }.count, dense = text.count(where: \.isDense)
        if text.count == 2, latin == 1, dense == 1 { return last.isASCII || first.isASCII }
        return text.count > 1 && latin == text.count && !text.contains(where: "AEIOUY".contains)
    }
}
