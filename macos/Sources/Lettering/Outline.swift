import AppKit
import CoreText

/// The outlines of a text in the font of the system, to compare what is on the screen with them. In points, from the place where
/// the text begins, y growing upward from the line it stands on.
struct Outline {
    /// Around all of the letters in one line.
    let box: CGRect
    /// From the beginning of the text to its end, with the room that the last letter keeps on its right.
    let advance: CGFloat
    /// From the bottom of the lowest character to the top of the highest one. Marks and small letters do not count.
    let characters: ClosedRange<CGFloat>

    /// Characters lower than this part of the highest one are small. The core goes by the same rule.
    private static let small: CGFloat = 0.8

    /// Nil when there is nothing to be seen.
    init?(_ text: String, language: String, style: BlockStyle) {
        let line = CTLineCreateWithAttributedString(
            LetteredText.make(text, language: language, style: style, size: style.size, hasAir: false))
        let box = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        guard !box.isNull, !box.isInfinite, box.width > 0, box.height > 0 else { return nil }
        var ends: [ClosedRange<CGFloat>] = []
        for run in CTLineGetGlyphRuns(line) as! [CTRun] {
            let count = CTRunGetGlyphCount(run)
            guard count > 0, let font = (CTRunGetAttributes(run) as NSDictionary)[kCTFontAttributeName] else { continue }
            var glyphs = [CGGlyph](repeating: 0, count: count), boxes = [CGRect](repeating: .zero, count: count)
            CTRunGetGlyphs(run, CFRange(location: 0, length: 0), &glyphs)
            CTFontGetBoundingRectsForGlyphs(font as! CTFont, .default, glyphs, &boxes, count)
            ends += boxes.filter { !$0.isNull && !$0.isInfinite && $0.height > 0 }.map { $0.minY...$0.maxY }
        }
        let highest = ends.map(Self.length).max() ?? 0, large = ends.filter { Self.length($0) >= Self.small * highest }
        guard let bottom = large.map(\.lowerBound).min(), let top = large.map(\.upperBound).max() else { return nil }
        self.box = box
        advance = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
        characters = bottom...top
    }

    /// How far the middle of a line is above the line that its letters stand on, compared with the size of the font. It is the same
    /// for all texts in a language, so that neighbors stand on the same line whatever their letters are.
    static func rise(of language: String) -> CGFloat {
        guard LetteredText.isDense(language) else { return MeasuredBlock.capitals / 2 }
        let sample = language.hasPrefix("ko") ? "한" : "国"
        guard let outline = Outline(sample, language: language, style: BlockStyle(size: 100)) else { return 0.38 }
        return (outline.characters.lowerBound + outline.characters.upperBound) / 200
    }

    static func length(_ range: ClosedRange<CGFloat>) -> CGFloat { range.upperBound - range.lowerBound }
}
