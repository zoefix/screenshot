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
    /// Where the bullet or the number is that was cut off in front of the text. Nil when there is none, or when nobody knows.
    var mark: CGRect?
}

/// Cuts blocks into what is translated together: lines that do not go on in the next one are texts of their own. Bullets, icons and
/// code do not belong to any of them, so they stay on the screen as they are.
struct PieceCutter {
    /// In degrees. Text that is slanted more cannot be replaced.
    private static let steepest = 15.0

    /// All lines of the page.
    private let seen: [SeenLine]
    /// How high the letters in a box are, in pixels. Nil when nobody can tell.
    private let letterHeight: (CGRect) -> CGFloat?
    /// How much of the beginning of a row is code, by the number of its first line. In UTF-16 units.
    private var code: [UInt32: Int] = [:]

    /// `blocks` are all of the page. The lines of a program may be in several of them.
    init(seen: [SeenLine], blocks: [ArrangedBlock], letterHeight: @escaping (CGRect) -> CGFloat? = { _ in nil }) {
        self.seen = seen
        self.letterHeight = letterHeight
        var lines: [(number: UInt32, line: ProgramFinder.Line)] = []
        for block in blocks {
            let rows = rows(of: block), texts = Self.texts(of: block)
            guard texts.count == rows.count else { continue }
            for (text, row) in zip(texts, rows) { lines.append((row.number, ProgramFinder.Line(text: text, area: row.area))) }
        }
        for (line, length) in zip(lines, ProgramFinder.code(in: lines.map(\.line))) where length > 0 { code[line.number] = length }
    }

    private static func texts(of block: ArrangedBlock) -> [String] {
        block.text.split(separator: "\n", omittingEmptySubsequences: false).map { String($0) }
    }

    func pieces(of block: ArrangedBlock) -> [Piece] {
        let rows = rows(of: block), kind = TextBlock.Kind(block.kind), texts = Self.texts(of: block)
        guard texts.count == rows.count else { return rows.isEmpty ? [] : [paragraph(block.text, rows, kind)] }

        let open = Self.openRanges(of: block.text)
        var pieces: [Piece] = [], start = 0
        for (text, row) in zip(texts, rows) {
            let line = start..<start + text.utf16.count, program = code[row.number] ?? 0
            start = line.upperBound + 1
            let words = open.map { $0.clamped(to: line) }.first { part in
                let part = max(part.lowerBound - line.lowerBound, program)..<max(part.upperBound - line.lowerBound, program)
                return text.part(part).contains(where: \.isLetter)
            }
            if let words {
                let code = text.part(0..<max(words.lowerBound - line.lowerBound, program)).count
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
        return unmarked(whole, rows[0], front: LineMark.length(in: text))
    }

    /// `code` is how many characters are in front of the words that people read.
    private func single(_ text: String, _ row: Row, _ kind: TextBlock.Kind, code: Int) -> Piece {
        let whole = Piece(kind: kind, text: text.trimmingCharacters(in: .whitespaces), area: row.area, lines: [row.area])
        guard row.isLevel, !text.isLeftward else { return Self.placed(whole, [row]) }
        let indentation = text.prefix(while: \.isWhitespace).count, words = text.dropFirst(code)
        // The rest of the line is a comment on the code in front of it.
        if code > indentation, LineMark.isComment(words.drop(while: \.isWhitespace)) {
            let front = code - indentation + words.prefix(while: \.isWhitespace).count
            return unmarked(whole, row, front: front + LineMark.length(in: String(whole.text.dropFirst(front))))
        }
        let mark = LineMark.length(in: whole.text)
        if mark > 0 { return unmarked(whole, row, front: mark) }
        let placed = row.words(), ends = IconFinder.ends(of: placed, height: letterHeight)
        let front = IconFinder.front(in: whole.text, placed), back = IconFinder.back(in: whole.text, placed, height: row.area.height)
        var piece = cut(whole, row, front: front, back: back)
        if front == 0, let start = ends.start { piece.lines[0] = CGRect(x: start, y: row.area.minY, width: piece.lines[0].maxX - start, height: row.area.height) }
        if back == 0, let end = ends.end { piece.lines[0].size.width = end - piece.lines[0].minX }
        piece.area = .around(piece.lines)
        return piece
    }

    /// Without so many characters at the beginning of the first line, which stay on the screen.
    private func unmarked(_ whole: Piece, _ row: Row, front: Int) -> Piece {
        var piece = cut(whole, row, front: front, back: 0)
        let start = piece.lines[0].minX
        // In the middle of a word it is only a guess where the text begins.
        guard start > row.area.minX, row.words().contains(where: { $0.area.minX == start }) else { return piece }
        piece.mark = CGRect(x: row.area.minX, y: row.area.minY, width: start - row.area.minX, height: row.area.height)
        return piece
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

    // MARK: Lines

    /// What stands in one line, although it may have been read in parts.
    private struct Row {
        /// That of its first line.
        let number: UInt32
        var parts: [SeenLine]

        var area: CGRect { .around(parts.map(\.area)) }
        var isUpright: Bool { area.height > 1.5 * area.width && parts.contains { $0.text.count > 2 } }
        var isStraight: Bool { parts.allSatisfy { $0.slant <= PieceCutter.steepest } }
        var isLevel: Bool { !isUpright && isStraight }

        func words() -> [PlacedWord] {
            parts.flatMap { part in part.words().map { PlacedWord(text: part.text.part($0.range), area: $0.area) } }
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
        for number in block.lines {
            let line = seen[Int(number)]
            if let last = rows.last?.parts.last, Self.isBeside(last, line) {
                rows[rows.count - 1].parts.append(line)
            } else {
                rows.append(Row(number: number, parts: [line]))
            }
        }
        return rows
    }

    private static func isBeside(_ line: SeenLine, _ next: SeenLine) -> Bool {
        let way: Direction = min(line.area.height / line.area.width, next.area.height / next.area.width) > 1.5 ? .down : .right
        return 2 * way.common(line.area, next.area) > min(way.breadth(of: line.area), way.breadth(of: next.area))
    }
}
