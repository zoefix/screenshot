import AppKit
import CoreText

/// A text the way typographers write it: with a little air between Chinese and Latin, and the font and the rules of its
/// language.
enum LetteredText {
    /// Compared with the size of the font.
    private static let air: CGFloat = 0.18

    /// Without air it looks the way other programs have written it.
    static func make(
        _ text: String, language: String, style: BlockStyle, size: CGFloat, isCondensed: Bool = false, isVertical: Bool = false,
        hasAir: Bool = true
    ) -> NSAttributedString {
        let result = NSMutableAttributedString(string: text, attributes: [
            .font: font(size: size, weight: style.weight, isMonospaced: style.isMonospaced, isCondensed: isCondensed),
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): color(style.color),
            NSAttributedString.Key(kCTLanguageAttributeName as String): language,
        ])
        let whole = NSRange(location: 0, length: result.length)
        if isVertical { result.addAttribute(NSAttributedString.Key(kCTVerticalFormsAttributeName as String), value: true, range: whole) }
        if isRightToLeft(language) {
            result.addAttribute(NSAttributedString.Key(kCTParagraphStyleAttributeName as String), value: leftward(), range: whole)
        }
        // Korean has spaces of its own there.
        if hasAir, isDense(language), !language.hasPrefix("ko") {
            for index in seams(in: text) { result.addAttribute(.kern, value: size * air, range: NSRange(location: index, length: 1)) }
        }
        return result
    }

    private static func font(size: CGFloat, weight: CGFloat, isMonospaced: Bool, isCondensed: Bool) -> NSFont {
        let weight = system(weight)
        if isMonospaced { return .monospacedSystemFont(ofSize: size, weight: weight) }
        return isCondensed ? .systemFont(ofSize: size, weight: weight, width: .condensed) : .systemFont(ofSize: size, weight: weight)
    }

    /// The context has the same color space, so the numbers arrive in the picture as they are.
    private static func color(_ value: UInt32) -> CGColor {
        CGColor(srgbRed: CGFloat(value >> 16 & 0xFF) / 255, green: CGFloat(value >> 8 & 0xFF) / 255, blue: CGFloat(value & 0xFF) / 255, alpha: 1)
    }

    /// Otherwise a sentence that begins with a Latin name would run from left to right as a whole.
    private static func leftward() -> CTParagraphStyle {
        withUnsafePointer(to: CTWritingDirection.rightToLeft) { (direction: UnsafePointer<CTWritingDirection>) -> CTParagraphStyle in
            let setting = CTParagraphStyleSetting(
                spec: .baseWritingDirection, valueSize: MemoryLayout<CTWritingDirection>.size, value: direction)
            return CTParagraphStyleCreate([setting], 1)
        }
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
        // The signs of keys, such as ⌘ and ⇧, stand among the letters.
        case 0x21E7, 0x2300...0x23FF: return .latin
        default: return scalar.properties.isAlphabetic || scalar.properties.numericType != nil ? .latin : .other
        }
    }

    // MARK: Languages

    static func isDense(_ language: String) -> Bool { ["zh", "ja", "ko", "yue"].contains(language.prefix { $0 != "-" }.lowercased()) }

    static func isRightToLeft(_ language: String) -> Bool { Locale.Language(identifier: language).characterDirection == .rightToLeft }
}
