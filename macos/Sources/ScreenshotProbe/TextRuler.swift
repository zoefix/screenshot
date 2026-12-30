import AppKit
import CoreText
@testable import ReaderKit

/// How far the letters of a text reach, compared with the size of its font. The check measures on its own, so that an error of the
/// reader service cannot hide behind itself.
struct TextRuler {
    /// From the line on which the text stands up to its highest letter, and down to its lowest one.
    let top: CGFloat
    let bottom: CGFloat
    /// How high above that line people see the middle: half way up the capital letters, or in the middle of the characters in Chinese,
    /// Japanese and Korean.
    let middle: CGFloat

    private static let size: CGFloat = 100

    init(_ text: String, language: String, weight: NSFont.Weight = .regular, isCode: Bool = false) {
        let font = isCode ? NSFont.monospacedSystemFont(ofSize: Self.size, weight: weight) : NSFont.systemFont(ofSize: Self.size, weight: weight)
        func box(_ text: String) -> CGRect {
            CTLineGetBoundsWithOptions(CTLineCreateWithAttributedString(Self.styled(text, language, font)), .useGlyphPathBounds)
        }
        let whole = box(text), characters = Set(text.filter(\.isDense)).map { box(String($0)) }, highest = characters.map(\.height).max() ?? 0
        // Signs such as 、 and small letters say nothing about it.
        let large = characters.filter { $0.height >= 0.8 * highest }
        top = whole.maxY / Self.size
        bottom = -whole.minY / Self.size
        middle = ((large.map(\.minY).min() ?? 0) + (large.map(\.maxY).max() ?? font.capHeight)) / 2 / Self.size
    }

    /// As much of a text as fits into a line that is so many times as wide as the font is large.
    static func beginning(of text: String, language: String, width: CGFloat) -> String {
        let typesetter = CTTypesetterCreateWithAttributedString(styled(text, language, .systemFont(ofSize: size)))
        let length = CTTypesetterSuggestClusterBreak(typesetter, 0, Double(width * size))
        return (text as NSString).substring(to: min(max(length, 1), text.utf16.count))
    }

    private static func styled(_ text: String, _ language: String, _ font: NSFont) -> NSAttributedString {
        NSAttributedString(string: text, attributes: [
            .font: font, NSAttributedString.Key(kCTLanguageAttributeName as String): language,
        ])
    }
}
