import Foundation
import ScreenshotCore
import ScreenshotKit

/// The text of a block the way an engine gets it, with markers such as ⟦1⟧ in place of what has to stay.
struct Passage: Sendable, Equatable {
    let id: Int
    let kind: TextBlock.Kind
    /// The original.
    let plain: String
    let marked: String
    /// What the markers stand for, in their order.
    let kept: [String]

    /// Nil for a block in which there is nothing to translate. `terms` without a translation stay as they are.
    static func all(of blocks: [PageBlock], terms: [TranslationTerm]) -> [Passage?] {
        let texts = blocks.map { TranslationBlock(id: UInt32(clamping: $0.id), kind: $0.kind.core, text: $0.text, maxChars: 0) }
        return zip(blocks, prepareTranslation(blocks: texts, glossary: terms)).map { block, prepared in
            guard case .text(let marked, let kept) = prepared else { return nil }
            return Passage(id: block.id, kind: block.kind, plain: block.text, marked: marked, kept: kept)
        }
    }

    /// The finished translation of the text with markers. Nil when one of them got lost.
    func restored(from translation: String, language: String, words: GlossaryWords? = nil) -> String? {
        completed(Punctuation.tidied(translation, language: language), words: words)
    }

    /// Puts what the markers stand for back into a text.
    func completed(_ text: String, words: GlossaryWords? = nil) -> String? {
        let parts = words.map { words in kept.map { words.translated(kept: $0) } } ?? kept
        return restoreTranslation(text: text, kept: parts)?.nonEmpty
    }

    /// The same for the plain text. Nil unless everything that has to stay is still in it.
    func confirmed(_ translation: String, language: String, words: GlossaryWords) -> String? {
        let text = Punctuation.tidied(translation, language: language)
        var found: [(place: Range<String.Index>, part: String)] = []
        // The longer ones first, because others may be a part of them.
        for part in kept.sorted(by: { $0.count > $1.count }) {
            let places = text.ranges(of: part).filter { place in !found.contains { $0.place.overlaps(place) } }
            guard let place = places.first(where: { GlossaryWords.isWhole($0, in: text) }) ?? places.first else { return nil }
            found.append((place, part))
        }
        var result = "", end = text.startIndex
        for (place, part) in found.sorted(by: { $0.place.lowerBound < $1.place.lowerBound }) {
            result += words.translated(String(text[end..<place.lowerBound]))
            result += words.translated(kept: part)
            end = place.upperBound
        }
        result += words.translated(String(text[end...]))
        return result.nonEmpty
    }
}

/// What the user wants to have translated in a certain way. A model is told about it. The system knows nothing of that, so these words
/// are kept away from it, and what the user has chosen takes their place in the end.
struct GlossaryWords: Sendable {
    /// All words of the glossary, to be kept.
    let terms: [TranslationTerm]
    /// Without a translation a word stays as it is.
    private let entries: [(word: String, translation: String?)]

    init(_ glossary: Glossary) {
        terms = glossary.entries.map { TranslationTerm(word: $0.word, translation: nil) }
        // The longer ones first, because others may be a part of them.
        entries = glossary.entries.map { (word: $0.word, translation: $0.translation) }.sorted { $0.word.count > $1.word.count }
    }

    /// Whether there is a word in a text that the user wants to have translated.
    func appear(in text: String) -> Bool { entries.contains { $0.translation != nil && text.contains($0.word) } }

    /// With the user's words in place of the original ones, wherever these are whole words.
    func translated(_ text: String) -> String {
        guard appear(in: text) else { return text }
        return replaced(in: text) { $0 ?? $1 }
    }

    /// The same for what was kept away from an engine. Addresses, code and the names of files stay as they are, whatever words they have.
    func translated(kept text: String) -> String {
        guard appear(in: text), !areAll(of: text) else { return translated(text) }
        var result = "", end = 0
        for range in PieceCutter.openRanges(of: text) {
            result += unitsTranslated(in: text.part(end..<range.lowerBound))
            result += translated(String(text.part(range)))
            end = range.upperBound
        }
        result += unitsTranslated(in: text.part(end..<text.utf16.count))
        return result
    }

    /// The only words in what stays are the units of numbers, as in "8 oz" or "16oz".
    private func unitsTranslated(in text: Substring) -> String {
        var isBehindNumber = false
        let parts = text.split(separator: " ", omittingEmptySubsequences: false).map { part -> String in
            let number = part.prefix { !$0.isLetter }, unit = part.dropFirst(number.count), endsWithDigit = number.last?.isNumber ?? false
            let isUnit = number.isEmpty ? isBehindNumber : endsWithDigit
            isBehindNumber = unit.isEmpty && endsWithDigit
            guard isUnit, let translation = entries.first(where: { $0.word == unit })?.translation else { return String(part) }
            return String(number) + translation
        }
        return parts.joined(separator: " ")
    }

    /// Whether these words are all there is to translate in a text. Signs, numbers and everything else that stays do not count.
    func areEverything(in text: String) -> Bool {
        guard appear(in: text) else { return false }
        if areAll(of: text) { return true }
        let open = PieceCutter.openRanges(of: text).map { String(text.part($0)) }
        return open.contains { appear(in: $0) } && open.allSatisfy { part in
            replaced(in: part) { _, _ in "" }.allSatisfy { $0.isWhitespace || $0.isNumber || $0.isPunctuation }
        }
    }

    /// Whether a text is nothing but these words.
    private func areAll(of text: String) -> Bool { replaced(in: text) { _, _ in "" }.allSatisfy(\.isWhitespace) }

    /// With something else in place of every whole word. `replacement` gets the translation, if there is one, and the word.
    private func replaced(in text: String, by replacement: (_ translation: String?, _ word: String) -> String) -> String {
        var result = "", rest = text[...], last: Character?
        while let first = rest.first {
            let entry = entries.first { entry in
                guard rest.hasPrefix(entry.word) else { return false }
                return !Self.isJoined(last, entry.word.first) && !Self.isJoined(entry.word.last, rest.dropFirst(entry.word.count).first)
            }
            if let entry {
                result += replacement(entry.translation, entry.word)
                last = entry.word.last
                rest = rest.dropFirst(entry.word.count)
            } else {
                result.append(first)
                last = first
                rest = rest.dropFirst()
            }
        }
        return result
    }

    /// Whether what stands at a place is not only a part of a longer word.
    static func isWhole(_ place: Range<String.Index>, in text: String) -> Bool {
        let part = text[place]
        return !isJoined(text[..<place.lowerBound].last, part.first) && !isJoined(part.last, text[place.upperBound...].first)
    }

    /// Whether two letters belong to the same word. Chinese and Japanese ones are words of their own.
    private static func isJoined(_ letter: Character?, _ next: Character?) -> Bool {
        guard let letter, let next else { return false }
        return letter.isLetter && next.isLetter && !letter.isDense && !next.isDense
    }
}

extension TextBlock.Kind {
    var core: TranslationKind {
        switch self {
        case .paragraph: .paragraph
        case .heading: .heading
        case .item: .listItem
        case .cell: .tableCell
        case .button: .button
        }
    }
}

extension String {
    fileprivate var nonEmpty: String? { allSatisfy(\.isWhitespace) ? nil : self }
}
