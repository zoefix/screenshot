import CoreGraphics
import CoreText
import Foundation

/// The text in a picture together with the place of every word, so that it can be selected like the text of a page.
/// Places in the text are in UTF-16 units, those in the picture in pixels.
public struct PictureText: Sendable {
    /// The way on which a line goes on.
    private enum Way { case right, left, down }

    private struct Word: Sendable {
        let range: Range<Int>
        let area: CGRect
    }

    private struct Line: Sendable {
        let words: [Word]
        let area: CGRect
        let way: Way

        var range: Range<Int> { words[0].range.lowerBound..<words[words.count - 1].range.upperBound }
    }

    public let text: String
    public let codes: [FoundCode]
    private let lines: [Line]
    private let blocks: [Range<Int>]

    public init(_ result: ReadResult) {
        var finder = PlaceFinder(result.text)
        var lines: [Line] = [], blocks: [Range<Int>] = []
        for block in result.blocks {
            let first = lines.count
            for line in block.lines {
                let places = finder.places(of: line.text)
                let words = line.words.compactMap { word -> Word? in
                    guard word.range.lowerBound >= 0, word.range.upperBound <= places.count else { return nil }
                    let found = places[word.range].compactMap(\.self)
                    guard let start = found.first, let end = found.last else { return nil }
                    return Word(range: start..<end + 1, area: word.area)
                }
                if !words.isEmpty { lines.append(Line(words: words, area: line.area, way: Self.way(of: line))) }
            }
            if lines.count > first { blocks.append(lines[first].range.lowerBound..<lines[lines.count - 1].range.upperBound) }
        }
        text = result.text
        codes = result.codes
        self.lines = lines
        self.blocks = blocks
    }

    public var isEmpty: Bool { lines.isEmpty }
    /// Of everything that can be selected.
    public var range: Range<Int> { 0..<text.utf16.count }
    /// One for each line.
    public var lineAreas: [CGRect] { lines.map(\.area) }

    public subscript(range: Range<Int>) -> String {
        (text as NSString).substring(with: NSRange(range.clamped(to: self.range)))
    }

    // MARK: From the picture to the text

    /// Whether there is text here, or no further away than `reach` times the height of the line.
    public func hasText(at point: CGPoint, reach: CGFloat = 0.25) -> Bool {
        lines.contains { line in
            let slack = -reach * min(line.area.width, line.area.height)
            return line.area.insetBy(dx: slack, dy: slack).contains(point)
        }
    }

    /// The place between two letters that is closest to a point, wherever that is. Nil without any text.
    public func place(closestTo point: CGPoint) -> Int? {
        guard let line = lines.min(by: { Self.distance($0.area, point) < Self.distance($1.area, point) }) else { return nil }
        // Beside a line the letters above or below the point count. Far below the text ends, and far above it begins.
        let beyond = line.way == .down ? line.area.minX - point.x : point.y - line.area.maxY
        let before = line.way == .down ? point.x - line.area.maxX : line.area.minY - point.y
        let breadth = min(line.area.width, line.area.height)
        if beyond > breadth { return line.range.upperBound }
        if before > breadth { return line.range.lowerBound }

        let position = Self.position(point, line.way)
        let extents = line.words.map { Self.extent($0.area, line.way) }
        guard position > extents[0].lowerBound else { return line.range.lowerBound }
        guard position < extents[extents.count - 1].upperBound else { return line.range.upperBound }
        let next = extents.firstIndex { position <= $0.upperBound } ?? extents.count - 1, word = line.words[next]
        guard position >= extents[next].lowerBound else {
            // Between two words.
            let isCloserToNext = next == 0 || extents[next].lowerBound - position < position - extents[next - 1].upperBound
            return isCloserToNext ? word.range.lowerBound : line.words[next - 1].range.upperBound
        }
        let length = extents[next].upperBound - extents[next].lowerBound
        let share = length > 0 ? (position - extents[next].lowerBound) / length : 0
        return edges(of: word, line.way).min { abs($0.share - share) < abs($1.share - share) }?.place
    }

    /// Everything that belongs to the same paragraph, or to the same cell of a table.
    public func paragraph(at place: Int) -> Range<Int>? {
        blocks.first { $0.contains(place) } ?? blocks.last { $0.upperBound == place }
    }

    public func code(at point: CGPoint) -> FoundCode? { codes.first { $0.area.contains(point) } }

    // MARK: From the text to the picture

    /// Where a part of the text is: one area for each line.
    public func areas(of range: Range<Int>) -> [CGRect] {
        lines.compactMap { line in
            let touched = line.words.filter { $0.range.overlaps(range) }
            guard let first = touched.first, let last = touched.last else { return nil }
            let start = position(of: max(range.lowerBound, first.range.lowerBound), in: first, line.way)
            let end = position(of: min(range.upperBound, last.range.upperBound), in: last, line.way)
            guard end > start else { return nil }
            return switch line.way {
            case .right: CGRect(x: start, y: line.area.minY, width: end - start, height: line.area.height)
            case .left: CGRect(x: -end, y: line.area.minY, width: end - start, height: line.area.height)
            case .down: CGRect(x: line.area.minX, y: start, width: line.area.width, height: end - start)
            }
        }
    }

    private func position(of place: Int, in word: Word, _ way: Way) -> CGFloat {
        let extent = Self.extent(word.area, way)
        let share = edges(of: word, way).min { abs($0.place - place) < abs($1.place - place) }?.share ?? 0
        return extent.lowerBound + share * (extent.upperBound - extent.lowerBound)
    }

    /// Where the letters of a word begin and end, as a share of its length. What is known is only the place of the whole
    /// word, but the system's font has about the same proportions as any other.
    private func edges(of word: Word, _ way: Way) -> [(place: Int, share: CGFloat)] {
        let ends = [(word.range.lowerBound, CGFloat(0)), (word.range.upperBound, CGFloat(1))]
        // The letters of Arabic change their form with their neighbors.
        guard word.range.count > 1, way != .left,
              let font = CTFontCreateUIFontForLanguage(.system, 24, nil) else { return ends }
        let letters = self[word.range] as NSString
        guard let string = CFAttributedStringCreate(nil, letters, [kCTFontAttributeName: font] as CFDictionary) else { return ends }
        let line = CTLineCreateWithAttributedString(string), width = CTLineGetTypographicBounds(line, nil, nil, nil)
        guard width > 0 else { return ends }
        var edges: [(Int, CGFloat)] = [ends[0]], index = 0
        while index < letters.length {
            index = NSMaxRange(letters.rangeOfComposedCharacterSequence(at: index))
            guard index < letters.length else { break }
            edges.append((word.range.lowerBound + index, CTLineGetOffsetForStringIndex(line, index, nil) / width))
        }
        return edges + [ends[1]]
    }

    // MARK: Directions

    private static func way(of line: TextLine) -> Way {
        if line.text.count > 2, line.area.height > 1.5 * line.area.width { return .down }
        let letters = line.text.unicodeScalars.filter(\.properties.isAlphabetic)
        let leftward = letters.count { letter in
            (0x590...0x8FF).contains(letter.value) || (0xFB1D...0xFDFF).contains(letter.value) || (0xFE70...0xFEFC).contains(letter.value)
        }
        return 2 * leftward > letters.count ? .left : .right
    }

    private static func position(_ point: CGPoint, _ way: Way) -> CGFloat {
        switch way {
        case .right: point.x
        case .left: -point.x
        case .down: point.y
        }
    }

    private static func extent(_ area: CGRect, _ way: Way) -> Range<CGFloat> {
        switch way {
        case .right: area.minX..<area.maxX
        case .left: -area.maxX..<(-area.minX)
        case .down: area.minY..<area.maxY
        }
    }

    private static func distance(_ area: CGRect, _ point: CGPoint) -> CGFloat {
        hypot(max(area.minX - point.x, 0, point.x - area.maxX), max(area.minY - point.y, 0, point.y - area.maxY))
    }
}

/// Finds the letters of lines again in the text that was made of them. The order is the same, only the spaces are
/// others, and a hyphen may be missing where a page has broken a word.
private struct PlaceFinder {
    private let text: [UInt16]
    private var next = 0

    init(_ text: String) { self.text = Array(text.utf16) }

    /// For each unit of the line its place in the text, if it has one.
    mutating func places(of line: String) -> [Int?] {
        line.utf16.map { unit in
            guard !Self.isSpace(unit) else { return nil }
            while next < text.count, Self.isSpace(text[next]) { next += 1 }
            guard next < text.count, text[next] == unit else { return nil }
            defer { next += 1 }
            return next
        }
    }

    private static func isSpace(_ unit: UInt16) -> Bool {
        Unicode.Scalar(unit).map(\.properties.isWhitespace) ?? false
    }
}
