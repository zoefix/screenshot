import CoreGraphics
import CoreText
import Lettering

/// A word of a line, or a single character of a dense writing.
struct PlacedWord: Sendable {
    let text: Substring
    let area: CGRect
}

/// Finds icons that have been read as letters: a magnifying glass is a Q, a tick is a v, and a battery is the character for a mouth.
/// They take more room than the letter would.
enum IconFinder {
    /// Words of a single letter, signs at the beginning of a word and signs at the end of one. None of them is an icon.
    private static let words = "AaIi", openings = "([{“‘\"'「『《〈【¿¡#$€£¥", closings = ".,:;!?…)]}”’\"'」』》〉】。，、！？：；）%°"
    /// What stands behind a magnifying glass.
    private static let searches = ["search", "find", "搜", "検索", "검색"]
    /// A space, compared with the size of the font.
    private static let space: CGFloat = 0.28

    /// How many characters at the beginning of a line are an icon in truth, together with the space behind it.
    static func front(in text: String, _ words: [PlacedWord]) -> Int {
        guard let sign = text.first, let first = words.first, let next = words.dropFirst().first, first.text.count == 1, first.text.first == sign else { return 0 }
        let rest = text.dropFirst().drop(while: \.isWhitespace), hasSpace = text.count - rest.count > 1
        guard let beginning = rest.first, hasSpace || beginning.isDense, rest.contains(where: \.isLetter), !sign.isNumber else { return 0 }
        guard sign.isDense || (!Self.words.contains(sign) && !openings.contains(sign)) || beginning.isDense else { return 0 }
        let length = text.count - rest.count, start = rest.lowercased()
        if "QOo".contains(sign), searches.contains(where: start.hasPrefix) { return length }

        let gap = next.area.minX - first.area.maxX
        if hasSpace, !sign.isDense, gap > (sign.isLetter ? 0.42 : 0.33) * first.area.height / 1.2 { return length }
        // From where the one begins to where the other does, compared with what that would be for a letter. The boxes around characters
        // are only right by about a fifth.
        let step = next.area.minX - first.area.minX, others = words.dropFirst()
        if let steps = steps(of: others) {
            let usual = sign.isDense ? steps.longest : width(of: String(sign)) * steps.usual
            return step > (usual + (hasSpace ? space * steps.usual : 0)) * (hasSpace ? 1.3 : sign.isDense ? 1.7 : 1.45) ? length : 0
        }
        let known = others.reduce(0) { $0 + width(of: String($1.text)) }, size = others.reduce(0) { $0 + $1.area.width } / max(known, 0.1)
        return step > 1.35 * (width(of: String(sign)) + space) * size && !areAllAsWide(others) ? length : 0
    }

    /// Letters that are all as wide as each other are further away from the next word than usual.
    private static func areAllAsWide(_ words: ArraySlice<PlacedWord>) -> Bool {
        let widths = words.filter { $0.text.count > 2 }.map { $0.area.width / CGFloat($0.text.count) }
        guard let least = widths.min(), let most = widths.max(), widths.count > 1 else { return false }
        return most < 1.06 * least
    }

    /// The same for the end of a line, where only a space tells.
    static func back(in text: String, _ words: [PlacedWord], height: CGFloat) -> Int {
        guard words.count > 1, let last = words.last, last.text.count == 1, let sign = last.text.first, text.last == sign else { return 0 }
        let space = text.dropLast().reversed().prefix(while: \.isWhitespace).count, size = height / 1.2
        guard space > 0, space + 1 < text.count, words.count > 2 || words.contains(where: { $0.text.count > 1 }) else { return 0 }
        let isWord = sign.isNumber || sign.isDense || (sign.isLetter ? !"vVxXyY".contains(sign) : closings.contains(sign))
        let gap = last.area.minX - words[words.count - 2].area.maxX
        return !isWord && gap > (sign.isLetter ? 0.6 : 0.33) * size ? 1 + space : 0
    }

    /// Where a line begins and ends without the icons that are in the box of its first or its last word, although nobody has read
    /// them. Nil where there is none. `height` is that of the letters in a box, as far as anybody can tell.
    static func ends(of words: [PlacedWord], height: (CGRect) -> CGFloat? = { _ in nil }) -> (start: CGFloat?, end: CGFloat?) {
        guard let first = words.first, let last = words.last, words.count > 1, !words.contains(where: { $0.text.contains(where: \.isDense) })
        else { return (nil, nil) }
        /// Nothing when the word is about as wide as the others say.
        func width(of word: PlacedWord, beside others: ArraySlice<PlacedWord>) -> CGFloat? {
            guard others.reduce(0, { $0 + $1.text.count }) > 3 else { return nil }
            let size = others.reduce(0) { $0 + $1.area.width } / others.reduce(0) { $0 + self.width(of: String($1.text)) }
            let usual = self.width(of: String(word.text)) * size
            return word.area.width > 1.3 * usual + 0.6 * size ? usual + 0.1 * size : nil
        }
        /// Where the word is without an icon. Nothing when there is none: a number is often larger than what it counts, and so are other words.
        func letters(of word: PlacedWord, beside others: ArraySlice<PlacedWord>, isFirst: Bool) -> CGRect? {
            guard !word.text.contains(where: \.isNumber), let room = width(of: word, beside: others) else { return nil }
            let area = CGRect(x: isFirst ? word.area.maxX - room : word.area.minX, y: word.area.minY, width: room, height: word.area.height)
            return isLarger(PlacedWord(text: word.text, area: area), than: others, height) ? nil : area
        }
        return (letters(of: first, beside: words.dropFirst(), isFirst: true)?.minX, letters(of: last, beside: words.dropLast(), isFirst: false)?.maxX)
    }

    /// Whether a word is written in a larger font than those beside it.
    private static func isLarger(_ word: PlacedWord, than others: ArraySlice<PlacedWord>, _ height: (CGRect) -> CGFloat?) -> Bool {
        /// That of capital letters. Where there is nothing as high as these, small letters were measured in their place.
        func capitals(_ text: String, _ area: CGRect) -> CGFloat? { height(area).map { MeasuredBlock.showsHeight(text) ? $0 : $0 / 0.75 } }
        guard let own = capitals(String(word.text), word.area), let usual = capitals(others.map(\.text).joined(), .around(others.map(\.area)))
        else { return false }
        return own > 1.25 * usual
    }

    /// The numbers of the pieces that are icons as a whole: a single character of which reading itself is not sure, or one with its name
    /// below it. Only the days of the week in a calendar look like that as well.
    static func icons(in pieces: [Piece], _ lines: [SeenLine]) -> Set<Int> {
        let doubtful = lines.filter { $0.confidence < 0.4 && $0.text.count == 1 }.map(\.area)
        let single = pieces.indices.filter { pieces[$0].text.count == 1 }
        return Set(single.filter { index in
            let area = pieces[index].area
            let hasName = pieces.contains { other in
                other.text.count > 1 && abs(other.area.midX - area.midX) < 0.3 * area.width && other.area.minY >= area.maxY
                    && other.area.minY - area.maxY < 1.2 * area.height
            }
            return hasName || (doubtful.contains(area) && single.count { abs(pieces[$0].area.midY - area.midY) < 0.5 * area.height } < 5)
        })
    }

    /// How far the characters of a dense writing are from each other. Nil when there are none.
    private static func steps(of words: ArraySlice<PlacedWord>) -> (usual: CGFloat, longest: CGFloat)? {
        let dense = words.prefix { $0.text.count == 1 && $0.text.first?.isDense == true }
        guard let last = dense.last else { return nil }
        let steps = (zip(dense, dense.dropFirst()).map { $1.area.minX - $0.area.minX } + [last.area.width]).sorted()
        return (steps[steps.count / 2], steps[steps.count - 1])
    }

    /// Compared with the size of the font, in that of the system.
    private static func width(of text: String) -> CGFloat {
        let font = CTFontCreateUIFontForLanguage(.system, 100, nil) ?? CTFontCreateWithName("Helvetica" as CFString, 100, nil)
        let line = CTLineCreateWithAttributedString(CFAttributedStringCreate(nil, text as CFString, [kCTFontAttributeName: font] as CFDictionary))
        return CTLineGetTypographicBounds(line, nil, nil, nil) / 100
    }
}
