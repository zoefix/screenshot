import AppKit
import CoreText

/// A text the way typographers write it: with a little air between Chinese and Latin, and the font and the rules of its
/// language.
nonisolated enum LetteredText {
    /// Compared with the size of the font.
    private static let air: CGFloat = 0.18

    static func make(_ text: String, language: String, style: BlockStyle, size: CGFloat) -> NSAttributedString {
        let result = NSMutableAttributedString(string: text, attributes: [
            .font: font(size: size, weight: style.weight, isMonospaced: style.isMonospaced),
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): color(style.color),
            NSAttributedString.Key(kCTLanguageAttributeName as String): language,
        ])
        for index in seams(in: text) { result.addAttribute(.kern, value: size * air, range: NSRange(location: index, length: 1)) }
        return result
    }

    static func font(size: CGFloat, weight: CGFloat, isMonospaced: Bool) -> NSFont {
        let weight = system(weight)
        return isMonospaced ? .monospacedSystemFont(ofSize: size, weight: weight) : .systemFont(ofSize: size, weight: weight)
    }

    private static func color(_ value: UInt32) -> CGColor {
        CGColor(srgbRed: CGFloat(value >> 16 & 0xFF) / 255, green: CGFloat(value >> 8 & 0xFF) / 255, blue: CGFloat(value & 0xFF) / 255, alpha: 1)
    }

    private static func system(_ weight: CGFloat) -> NSFont.Weight {
        switch weight {
        case ..<350: .light
        case ..<450: .regular
        case ..<550: .medium
        case ..<650: .semibold
        case ..<800: .bold
        default: .heavy
        }
    }

    /// The UTF-16 places of the characters after which the script changes between Chinese, Japanese or Korean and Latin
    /// letters or digits, with nothing in between.
    static func seams(in text: String) -> [Int] {
        var seams: [Int] = [], place = 0
        var before: (kind: Kind, place: Int)?
        for character in text {
            let kind = kind(of: character)
            if let before, before.kind != .other, kind != .other, before.kind != kind { seams.append(before.place) }
            // The last unit of a character carries its spacing.
            before = (kind, place + character.utf16.count - 1)
            place += character.utf16.count
        }
        return seams
    }

    private enum Kind { case dense, latin, other }

    private static func kind(of character: Character) -> Kind {
        guard let scalar = character.unicodeScalars.first else { return .other }
        switch scalar.value {
        case 0x3040...0x30FF, 0x3400...0x4DBF, 0x4E00...0x9FFF, 0xAC00...0xD7AF, 0xF900...0xFAFF, 0x20000...0x3FFFF: return .dense
        default: return scalar.properties.isAlphabetic || scalar.properties.numericType != nil ? .latin : .other
        }
    }

    static func isDense(_ language: String) -> Bool { ["zh", "ja", "ko", "yue"].contains(language.prefix { $0 != "-" }.lowercased()) }
}
