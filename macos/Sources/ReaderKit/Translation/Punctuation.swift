import Foundation
import ScreenshotCore

/// Tidies up what an engine has written, the way people write the language. Markers such as ⟦1⟧ still stand for what has to stay, so
/// nothing of that can be changed.
enum Punctuation {
    static func tidied(_ text: String, language: String) -> String {
        let lines = unmixed(text, language: language).split(separator: "\n", omittingEmptySubsequences: false).map { line -> String in
            let plain = squeezed(line)
            let tidy = isWide(language) ? wide(plain, language: language) : narrow(plain, language: language)
            return tidy.trimmingCharacters(in: .whitespaces)
        }
        return lines.joined(separator: "\n").trimmingCharacters(in: .newlines)
    }

    /// Some models from mainland China write a simplified character in traditional Chinese now and then, and others the other way round.
    private static func unmixed(_ text: String, language: String) -> String {
        guard code(of: language) == "zh", text.contains(where: \.isDense) else { return text }
        return unmixedChinese(text: text, isTraditional: isSameLanguage(one: language, other: "zh-Hant"))
    }

    /// Whether the signs of a language are as wide as its characters.
    static func isWide(_ language: String) -> Bool { ["zh", "yue", "ja"].contains(code(of: language)) }

    private static func code(of language: String) -> String { language.prefix { $0 != "-" && $0 != "_" }.lowercased() }

    /// With one space in place of several, and one sign in place of three dots.
    private static func squeezed(_ line: Substring) -> String {
        var result = "", dots = 0
        for letter in line {
            dots = letter == "." || letter == "。" ? dots + 1 : 0
            if dots == 3 {
                result.removeLast(2)
                result.append("…")
            } else if dots < 3, letter != " " || result.last != " " {
                result.append(letter)
            }
        }
        return result
    }

    // MARK: Chinese and Japanese

    private static let widened: [Character: Character] = [
        ",": "，", ".": "。", "!": "！", "?": "？", ":": "：", ";": "；", "(": "（", ")": "）",
    ]
    /// They bring room of their own, so there is no space beside them.
    private static let wideSigns: Set<Character> = Set("，。！？：；、（）「」『』《》〈〉【】“”…—・")

    private static func wide(_ line: String, language: String) -> String {
        guard line.contains(where: \.isDense) else { return line }
        var letters = Array(quoted(line, language: language))
        for index in letters.indices {
            guard let sign = widened[letters[index]], isWidened(index, in: letters) else { continue }
            letters[index] = sign == "，" && code(of: language) == "ja" ? "、" : sign
        }
        var result = ""
        for (index, letter) in letters.enumerated() {
            if letter == " ", let before = result.last, index + 1 < letters.count, isTight(before, letters[index + 1]) { continue }
            result.append(letter)
        }
        return result
    }

    /// In Taiwan and in Japan quotes look different. None of them changes when one is missing.
    static func quoted(_ text: String, language: String) -> String {
        let quotes: Set<Character> = ["\"", "“", "”"]
        guard text.contains(where: quotes.contains), isWide(language), text.contains(where: \.isDense),
              Locale.Language(identifier: language).script?.identifier != "Hans" else { return text }
        var result = "", isOpen = false, last: Character = " "
        for letter in text {
            // Right behind a number it stands for inches, unless there is a quote to close.
            let isQuote = quotes.contains(letter) && (isOpen || letter == "“" || !last.isNumber)
            if isQuote { isOpen.toggle() }
            result.append(isQuote ? (isOpen ? "「" : "」") : letter)
            last = letter
        }
        return isOpen ? text : result
    }

    /// Whether a sign belongs to a sentence in Chinese or Japanese, and not to a number, an address or a Latin word.
    private static func isWidened(_ index: Int, in letters: [Character]) -> Bool {
        let before = letters[..<index].last(where: { $0 != " " }), after = letters[(index + 1)...].first(where: { $0 != " " })
        let isAfterDense = before?.isDense ?? false, isBeforeDense = after?.isDense ?? false
        // Between the words of a sentence there is a space behind it, and none in "12:30" or "example.com".
        let isAttached = index + 1 < letters.count && letters[index + 1] != " "
        switch letters[index] {
        case "(":
            guard let end = letters[index...].firstIndex(of: ")") else { return false }
            return isAfterDense || letters[index...end].contains(where: \.isDense)
        case ")":
            return letters[..<index].last(where: { $0 == "(" || $0 == "（" }) == "（"
        case ".":
            if isAfterDense { return !isAttached || isBeforeDense }
            return after == nil && letters.count(where: \.isDense) > 2
        default:
            return isAfterDense || isBeforeDense || !isAttached
        }
    }

    /// Whether there is no space between two letters. The typesetter puts a little air between Chinese and Latin ones.
    private static func isTight(_ before: Character, _ after: Character) -> Bool {
        if wideSigns.contains(before) || wideSigns.contains(after) { return true }
        return (before.isDense && (after.isDense || isWord(after))) || (isWord(before) && after.isDense)
    }

    /// Markers stand for words as well, and so do the signs of keys.
    private static func isWord(_ letter: Character) -> Bool { letter.isLetter || letter.isNumber || "⟦⟧⌘⌥⇧⌃".contains(letter) }

    // MARK: Other languages

    private static let narrowed: [Character: String] = [
        "，": ", ", "、": ", ", "。": ". ", "！": "! ", "？": "? ", "：": ": ", "；": "; ", "（": " (", "）": ") ",
        "「": "“", "」": "”", "『": "“", "』": "”",
    ]

    /// Engines sometimes leave the signs of the original where they were.
    private static func narrow(_ line: String, language: String) -> String {
        // Korean has some of these quotes, too.
        let kept: Set<Character> = code(of: language) == "ko" ? ["「", "」", "『", "』"] : []
        guard line.contains(where: { narrowed[$0] != nil && !kept.contains($0) }) else { return line }
        let plain = line.map { letter in kept.contains(letter) ? String(letter) : narrowed[letter] ?? String(letter) }.joined()
        var result = ""
        for letter in plain {
            if letter == " ", result.last == " " { continue }
            if result.last == " ", ",.!?:;)”".contains(letter) { result.removeLast() }
            result.append(letter)
        }
        return result
    }
}
