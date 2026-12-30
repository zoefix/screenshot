import CoreGraphics
import ScreenshotCore

/// What the letters of a block on the screen tell about it. Everything is in points from the top left corner, y growing down.
public struct MeasuredBlock: Sendable, Equatable {
    public var style: BlockStyle
    /// Around the letters of each line, as closely as it could be measured.
    public var lines: [CGRect]
    /// From where the text begins to where its longest line ends, as high as lines of this size are.
    public var area: CGRect
    /// The middle of the first line: half way up the capital letters, or that of the characters in Chinese, Japanese and Korean.
    /// In a text that runs down it is the middle of the first column.
    public var middle: CGFloat
    /// The text runs down, in columns from right to left.
    public var isVertical: Bool
}

extension MeasuredBlock {
    /// Capital letters of the system's font are this high compared with its size, high small ones that high, and most characters
    /// of Chinese, Japanese and Korean fonts that high.
    static let capitals: CGFloat = 0.705
    private static let ascenders: CGFloat = 0.735
    private static let characters: CGFloat = 0.92
    /// The space between two words.
    private static let space: CGFloat = 0.28
    private static let sizes: ClosedRange<CGFloat> = 6...400

    /// `boxes` are those of the lines, as reading has found them, and `looks` what the core has seen in the first of them. Nil when
    /// that is nothing.
    public init?(_ text: String, language: String, looks: [TextLook?], boxes: [CGRect], isDense: Bool, isVertical: Bool, scale: CGFloat) {
        let seen = looks.compactMap(\.self)
        guard let largest = seen.max(by: { $0.ink.width * $0.ink.height < $1.ink.width * $1.ink.height }), looks.count <= boxes.count
        else { return nil }
        let lines: [CGRect] = boxes.enumerated().map { index, box in
            guard index < looks.count, let look = looks[index] else { return box }
            return Self.box(of: look.ink, scale: scale)
        }
        var style = BlockStyle(
            // The longest line tells more than one with a single character in it.
            size: 13, weight: isVertical ? 400 : CGFloat(largest.weight), isMonospaced: seen.allSatisfy(\.isMonospaced),
            isDense: isDense, color: BlockStyle.readable(largest.color, on: largest.background))
        // The core measures the height of the capital letters best. In a column it would take all of the letters for a single one.
        let height = isVertical ? Self.middle(lines.map(\.width)) : Self.middle(seen.map { CGFloat($0.height) }) / scale
        let first = Self.clamped(height / (isDense ? Self.characters : Self.capitals))
        style.size = first
        var outline = Outline(text, language: language, style: style), drawn = first
        // The font of the system has other shapes at other sizes, so whatever was far off is compared once more.
        for _ in 0..<3 {
            guard let made = outline else { break }
            let size = Self.size(first, text, made, of: drawn, lines, boxes, height: height, isDense, isVertical, scale)
            style.size = size
            guard abs(size / drawn - 1) > 0.05 else { break }
            (outline, drawn) = (Outline(text, language: language, style: style), size)
        }
        let growth = style.size / drawn
        if boxes.count > 1 {
            let (start, end) = (boxes[0], boxes[boxes.count - 1])
            style.lineHeight = abs(isVertical ? start.midX - end.midX : end.midY - start.midY) / CGFloat(boxes.count - 1)
        }
        let whole = lines.reduce(CGRect.null) { $0.union($1) }
        self.lines = lines
        self.isVertical = isVertical
        guard !isVertical else {
            self.style = style
            middle = lines[0].midX
            area = whole
            return
        }

        middle = Self.middle(of: lines, box: boxes[0], outline, growth, style)
        // Every letter keeps some room of its own on both sides. The texts in a column begin at the same place all the same.
        let before = (outline?.box.minX ?? 0) * growth, after = outline.map { ($0.advance - $0.box.maxX) * growth } ?? 0
        let usual = 0.05 * style.size, isLeftward = LetteredText.isRightToLeft(language)
        let begin = lines[0].minX - before, others = lines.dropFirst().map(\.minX).min().map { $0 - usual } ?? begin
        let left = isLeftward ? whole.minX : min(begin, others), right = whole.maxX + (lines.count == 1 ? max(after, 0) : usual)
        if !isLeftward, begin - left > 0.6 * style.size { style.indent = begin - left }
        self.style = style
        area = CGRect(
            x: left, y: middle - 0.6 * style.size, width: max(right - left, 1),
            height: CGFloat(lines.count - 1) * (style.lineHeight ?? 0) + 1.2 * style.size)
    }

    /// The ink on the screen reaches about half a pixel further than the outlines on every side.
    private static func box(of ink: PixelRect, scale: CGFloat) -> CGRect {
        CGRect(
            x: (CGFloat(ink.x) + 0.5) / scale, y: (CGFloat(ink.y) + 0.5) / scale, width: max(CGFloat(ink.width) - 1, 0.5) / scale,
            height: max(CGFloat(ink.height) - 1, 0.5) / scale)
    }

    // MARK: Size

    /// The size with which the font of the system looks as large as the original. `first` is what the height of the letters says, and
    /// `drawn` the size that `outline` was made with.
    private static func size(
        _ first: CGFloat, _ text: String, _ outline: Outline, of drawn: CGFloat, _ lines: [CGRect], _ boxes: [CGRect], height: CGFloat,
        _ isDense: Bool, _ isVertical: Bool, _ scale: CGFloat
    ) -> CGFloat {
        // Where the page has broken the text, spaces and the room around signs are not to be seen.
        let breaks = CGFloat(lines.count - 1) * (isDense ? 0.15 : space)
        let length = lines.reduce(0) { $0 + (isVertical ? $1.height : $1.width) }
        let byLength = drawn * length / max(outline.box.width - breaks * drawn, 1)
        var byHeight = first
        if isDense, !isVertical {
            byHeight = drawn * height / max(Outline.length(outline.characters), 0.1 * drawn)
            // The strokes of a few characters, such as 二, are taken for several.
            if byHeight < 0.6 * middle(boxes.map(\.height)) / 1.15 { byHeight = byLength }
        } else if !isDense, !showsHeight(text) {
            byHeight = drawn * middle(lines.map(\.height)) / outline.box.height
        }
        // From its beginning to its end a line has many more pixels than from top to bottom. But that only tells the size when the
        // font is as wide as that of the system.
        let slack = 0.03 + 0.5 / (height * scale), isAsWide = abs(byLength / byHeight - 1) <= slack
        let size = isAsWide ? (lines.count == 1 ? byLength : (byLength + byHeight) / 2) : byHeight
        // Designers use whole and half points.
        return clamped((size * 2).rounded() / 2)
    }

    private static func middle(_ values: [CGFloat]) -> CGFloat { values.sorted()[values.count / 2] }

    /// Whether some of the letters are as high as capitals. Without them the core cannot tell how large the others are.
    private static func showsHeight(_ text: String) -> Bool {
        text.unicodeScalars.contains { letter in
            letter.properties.isUppercase || letter.properties.numericType != nil || "bdfhijklt".unicodeScalars.contains(letter)
        }
    }

    private static func clamped(_ size: CGFloat) -> CGFloat { min(max(size, sizes.lowerBound), sizes.upperBound) }

    // MARK: Place

    private static func middle(of lines: [CGRect], box: CGRect, _ outline: Outline?, _ growth: CGFloat, _ style: BlockStyle) -> CGFloat {
        guard let outline else { return box.midY }
        let top = outline.box.maxY * growth, bottom = outline.box.minY * growth, base: CGFloat
        if lines.count == 1 {
            base = (lines[0].minY + top + lines[0].maxY + bottom) / 2
        } else {
            // Nobody knows which letters are in which line, but nearly every one has a high letter.
            let usual = style.isDense ? outline.characters.upperBound * growth : min(top, ascenders * style.size)
            base = middle(lines.enumerated().map { index, line in line.minY + usual - CGFloat(index) * (style.lineHeight ?? 0) })
        }
        let characters = (outline.characters.lowerBound + outline.characters.upperBound) / 2 * growth
        let middle = base - (style.isDense ? characters : capitals / 2 * style.size)
        return abs(middle - box.midY) <= 0.4 * style.size ? middle : box.midY
    }
}
