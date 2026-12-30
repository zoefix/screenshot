import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit

/// A text on a page that is translated by itself, before anybody knows its language.
struct Piece: Equatable, Sendable {
    var kind: TextBlock.Kind
    var text: String
    var area: CGRect
    /// The box of each line. Empty when nothing can be written there.
    var lines: [CGRect]
    /// It is code, or something else that nobody translates.
    var isKept = false
}

/// Cuts blocks into what is translated together: lines that do not go on in the next one are texts of their own. Bullets, icons and
/// code do not belong to any of them, so they stay on the screen as they are.
struct PieceCutter {
    /// In degrees. Text that is slanted more cannot be replaced.
    private static let steepest = 15.0

    /// All lines of the page.
    let seen: [SeenLine]

    func pieces(of block: ArrangedBlock) -> [Piece] {
        let rows = rows(of: block), kind = TextBlock.Kind(block.kind)
        let texts = block.text.split(separator: "\n", omittingEmptySubsequences: false).map { String($0) }
        guard texts.count == rows.count else { return rows.isEmpty ? [] : [paragraph(block.text, rows, kind)] }

        let open = Self.openRanges(of: block.text)
        var pieces: [Piece] = [], start = 0
        for (text, row) in zip(texts, rows) {
            let line = start..<start + text.utf16.count
            start = line.upperBound + 1
            let words = open.map { $0.clamped(to: line) }.first { part in
                text.part(part.lowerBound - line.lowerBound..<part.upperBound - line.lowerBound).contains(where: \.isLetter)
            }
            if let words {
                let code = text.part(0..<words.lowerBound - line.lowerBound).count
                pieces.append(single(text, row, texts.count > 1 && kind == .paragraph ? .item : kind, code: code))
            } else if let last = pieces.last, last.isKept {
                pieces[pieces.count - 1] = Piece(
                    kind: last.kind, text: last.text + "\n" + text, area: last.area.union(row.area), lines: last.lines + [row.area], isKept: true)
            } else {
                pieces.append(Piece(kind: kind, text: text, area: row.area, lines: [row.area], isKept: true))
            }
        }
        return pieces
    }

    /// Which parts of a text are left to a translation, in UTF-16 units. Everything else is code, an address or a number.
    static func openRanges(of text: String) -> [Range<Int>] {
        let block = TranslationBlock(id: 0, kind: .paragraph, text: text, maxChars: 0)
        guard case .text(let prepared, let kept)? = prepareTranslation(blocks: [block], glossary: []).first else { return [] }
        var ranges: [Range<Int>] = [], place = 0, rest = Substring(prepared)
        for (index, part) in kept.enumerated() {
            guard let marker = rest.range(of: "⟦\(index + 1)⟧") else { break }
            let length = rest[..<marker.lowerBound].utf16.count
            if length > 0 { ranges.append(place..<place + length) }
            place += length + part.utf16.count
            rest = rest[marker.upperBound...]
        }
        if !rest.isEmpty { ranges.append(place..<place + rest.utf16.count) }
        return ranges
    }

    // MARK: Kinds of pieces

    private func paragraph(_ text: String, _ rows: [Row], _ kind: TextBlock.Kind) -> Piece {
        let boxes = rows.map(\.area), whole = Piece(kind: kind, text: text, area: .around(boxes), lines: boxes)
        guard rows.allSatisfy(\.isLevel), !text.isLeftward else { return Self.placed(whole, rows) }
        return cut(whole, rows[0], front: LineMark.length(in: text), back: 0)
    }

    /// `code` is how many characters are in front of the words that people read.
    private func single(_ text: String, _ row: Row, _ kind: TextBlock.Kind, code: Int) -> Piece {
        let whole = Piece(kind: kind, text: text.trimmingCharacters(in: .whitespaces), area: row.area, lines: [row.area])
        guard row.isLevel, !text.isLeftward else { return Self.placed(whole, [row]) }
        let indentation = text.prefix(while: \.isWhitespace).count, words = text.dropFirst(code)
        // The rest of the line is a comment on the code in front of it.
        if code > indentation, LineMark.isComment(words.drop(while: \.isWhitespace)) {
            let front = code - indentation + words.prefix(while: \.isWhitespace).count
            return cut(whole, row, front: front + LineMark.length(in: String(whole.text.dropFirst(front))), back: 0)
        }
        let mark = LineMark.length(in: whole.text)
        if mark > 0 { return cut(whole, row, front: mark, back: 0) }
        let icons = Self.icons(in: whole.text, row)
        return cut(whole, row, front: icons.front, back: icons.back)
    }

    /// Without so many characters at the beginning of the first line and at its end.
    private func cut(_ piece: Piece, _ row: Row, front: Int, back: Int) -> Piece {
        guard front + back > 0, front + back < piece.text.count else { return piece }
        let start = row.edge(after: piece.text.prefix(front).count { !$0.isWhitespace }, isFront: true)
        let end = row.edge(after: piece.text.suffix(back).count { !$0.isWhitespace }, isFront: false)
        guard let start, let end, start < end else { return piece }
        var piece = piece
        piece.text = piece.text.dropFirst(front).dropLast(back).trimmingCharacters(in: .whitespaces)
        piece.lines[0] = CGRect(x: start, y: row.area.minY, width: end - start, height: row.area.height)
        piece.area = .around(piece.lines)
        return piece
    }

    /// Only Chinese, Japanese and Korean run down. Everything else that is not level has been turned.
    private static func placed(_ piece: Piece, _ rows: [Row]) -> Piece {
        let isDense = 2 * piece.text.count(where: \.isDense) > piece.text.count(where: \.isLetter), upright = rows.count(where: \.isUpright)
        // The last column may have a single character, which is as wide as it is high.
        if rows.allSatisfy(\.isStraight), upright == 0 || (isDense && 2 * upright > rows.count) { return piece }
        var piece = piece
        piece.lines = []
        return piece
    }

    // MARK: Icons

    /// Words of a single letter, signs at the beginning of a word and signs at the end of one. None of them is an icon.
    private static let words = "AaIi", openings = "([{“‘\"'「『《〈【¿¡#$€£¥", closings = ".,:;!?…)]}”’\"'」』》〉】。，、！？：；）%°"
    /// Characters that look like a box or a circle.
    private static let boxes = "口回日田目〇"

    /// How many characters at both ends of a line are icons in truth. Reading takes a magnifying glass for a Q and an arrow for a
    /// bracket, but there is more room beside them than between words.
    private static func icons(in text: String, _ row: Row) -> (front: Int, back: Int) {
        let parts = text.split(separator: " ")
        guard parts.count > 1, let first = parts.first, let last = parts.last, first.count == 1 || last.count == 1 else { return (0, 0) }
        let words = row.words(), size = row.area.height / 1.2, end = words.count - 1
        guard end > 1 || (end == 1 && words.contains { $0.text.count > 1 }) else { return (0, 0) }
        var front = 0, back = 0
        if first.count == 1, words[0].text == first, let sign = first.first {
            let isWord = sign.isNumber || (sign.isDense ? !boxes.contains(sign) : Self.words.contains(sign) || openings.contains(sign))
            let gap = words[1].area.minX - words[0].area.maxX
            if !isWord, gap > (sign.isLetter ? 0.42 : 0.33) * size { front = text.count - text.dropFirst().drop(while: \.isWhitespace).count }
        }
        if last.count == 1, words[end].text == last, let sign = last.first {
            let isWord = sign.isNumber || sign.isDense || (sign.isLetter ? !"vVxXyY".contains(sign) : closings.contains(sign))
            let gap = words[end].area.minX - words[end - 1].area.maxX
            if !isWord, gap > (sign.isLetter ? 0.6 : 0.33) * size { back = 1 + text.dropLast().reversed().prefix(while: \.isWhitespace).count }
        }
        return (front, back)
    }

    // MARK: Lines

    /// What stands in one line, although it may have been read in parts.
    private struct Row {
        var parts: [SeenLine]

        var area: CGRect { .around(parts.map(\.area)) }
        var isUpright: Bool { area.height > 1.5 * area.width && parts.contains { $0.text.count > 2 } }
        var isStraight: Bool { parts.allSatisfy { $0.slant <= PieceCutter.steepest } }
        var isLevel: Bool { !isUpright && isStraight }

        func words() -> [(text: Substring, area: CGRect)] {
            parts.flatMap { part in part.words().map { (text: part.text.part($0.range), area: $0.area) } }
        }

        /// Where the text begins without so many letters at its beginning, or ends without so many at its end.
        func edge(after count: Int, isFront: Bool) -> CGFloat? {
            guard count > 0 else { return isFront ? area.minX : area.maxX }
            var left = count
            for word in isFront ? words() : words().reversed() {
                let letters = word.text.count
                if left < letters {
                    let part = word.area.part(isFront ? left..<letters : 0..<letters - left, of: letters)
                    return isFront ? part.minX : part.maxX
                }
                left -= letters
            }
            return nil
        }
    }

    private func rows(of block: ArrangedBlock) -> [Row] {
        var rows: [Row] = []
        for line in block.lines.map({ seen[Int($0)] }) {
            if let last = rows.last?.parts.last, Self.isBeside(last, line) {
                rows[rows.count - 1].parts.append(line)
            } else {
                rows.append(Row(parts: [line]))
            }
        }
        return rows
    }

    private static func isBeside(_ line: SeenLine, _ next: SeenLine) -> Bool {
        let way: Direction = min(line.area.height / line.area.width, next.area.height / next.area.width) > 1.5 ? .down : .right
        return 2 * way.common(line.area, next.area) > min(way.breadth(of: line.area), way.breadth(of: next.area))
    }
}
