import Foundation
import NaturalLanguage
import ScreenshotCore

/// Finds out what language the texts on a page are in. "Share" alone could be anything, so all of them have a say in it.
struct LanguageFinder {
    /// The language of most of the text. Nil when nobody can tell.
    let main: String?
    /// How much text there is in each language, among the texts that leave no doubt.
    private let known: [String: Int]
    /// The user knows better.
    private let chosen: String?

    /// A text of at least so many letters tells its language by itself, if the system is as sure as that.
    private static let enough = 16, certain = 0.7
    /// Up to this length Japanese is often written without any letter of its own.
    private static let shortest = 12

    init(_ texts: [String], chosen: String? = nil) {
        var known: [String: Int] = [:], doubtful: [String: Int] = [:]
        for text in texts {
            guard let language = mainLanguage(text: text) else { continue }
            if Self.mayBeJapanese(text, language) {
                doubtful[language, default: 0] += Self.weight(of: text)
            } else {
                known[language, default: 0] += Self.weight(of: text)
            }
        }
        let japanese = known["ja", default: 0], chinese = known.filter { $0.key.hasPrefix("zh") }.values.reduce(0, +)
        let isJapanese = japanese > chinese && 6 * japanese >= doubtful.values.reduce(0, +)
        for (language, weight) in doubtful { known[isJapanese ? "ja" : language, default: 0] += weight }
        // Without any character that differs, Chinese is written like the rest of the page.
        if let either = known.removeValue(forKey: "zh") {
            let own = Self.chinese(in: known)
            known[own, default: 0] += either
        }
        let most = known.max { ($0.value, $1.key) < ($1.value, $0.key) }?.key
        self.known = known
        self.chosen = chosen
        main = chosen ?? most ?? Self.guess(texts.joined(separator: " "), hints: [:], least: 0.5)
    }

    /// Letters of Chinese, Japanese and Korean say more than others.
    static func weight(of text: String) -> Int {
        text.reduce(0) { $0 + ($1.isDense ? 3 : $1.isLetter ? 1 : 0) }
    }

    func language(of text: String) -> String? {
        if let chosen, Self.canBeWritten(text, in: chosen) { return chosen }
        guard let language = mainLanguage(text: text) else { return self.language(ofUnclear: text) }
        if main == "ja", Self.mayBeJapanese(text, language) { return "ja" }
        return language == "zh" ? Self.chinese(in: known) : language
    }

    private func language(ofUnclear text: String) -> String? {
        guard text.contains(where: \.isLetter) else { return nil }
        let all = max(known.values.reduce(0, +), 1), hints = known.mapValues { max(Double($0) / Double(all), 0.05) }
        if text.count(where: \.isLetter) >= Self.enough, let language = Self.guess(text, hints: hints, least: Self.certain) { return language }
        if let main, Self.canBeWritten(text, in: main) { return main }
        // On a page in another script, Latin letters are mostly English.
        return Self.canBeWritten(text, in: "en") ? "en" : Self.guess(text, hints: hints, least: 0.5)
    }

    private static func guess(_ text: String, hints: [String: Double], least: Double) -> String? {
        let recognizer = NLLanguageRecognizer()
        recognizer.languageHints = Dictionary(uniqueKeysWithValues: hints.map { (NLLanguage(rawValue: $0.key), $0.value) })
        recognizer.processString(String(text.prefix(2_000)))
        guard let best = recognizer.languageHypotheses(withMaximum: 1).first, best.value >= least, best.key != .undetermined else { return nil }
        return best.key.rawValue
    }

    // MARK: Scripts

    private enum Script { case latin, dense, other }

    private static func mayBeJapanese(_ text: String, _ language: String) -> Bool {
        language.hasPrefix("zh") && text.count(where: \.isDense) <= shortest
    }

    /// The way in which Chinese is written on the page.
    private static func chinese(in known: [String: Int]) -> String {
        known["zh-Hans", default: 0] > known["zh-Hant", default: 0] ? "zh-Hans" : "zh-Hant"
    }

    /// Whether the letters of a text are those that a language is written with.
    private static func canBeWritten(_ text: String, in language: String) -> Bool {
        let dense = text.count(where: \.isDense), latin = text.count(where: \.isLatin)
        return switch script(of: language) {
        case .dense: dense > 0
        case .latin: latin > 0 && latin >= dense
        case .other: text.count(where: \.isLetter) > dense + latin
        }
    }

    private static func script(of language: String) -> Script {
        switch Locale.Language(identifier: language).script?.identifier {
        case "Hans", "Hant", "Jpan", "Kore": .dense
        case "Latn": .latin
        default: .other
        }
    }
}

extension Character {
    fileprivate var isLatin: Bool {
        guard isLetter, let value = unicodeScalars.first?.value else { return false }
        return value < 0x250 || (0x1E00..<0x1F00).contains(value)
    }
}
