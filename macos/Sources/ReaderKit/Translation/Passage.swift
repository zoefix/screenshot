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
        let parts = words.map { words in kept.map { words.translated($0) } } ?? kept
        return restoreTranslation(text: text, kept: parts)?.nonEmpty
    }

    /// The same for the plain text. Nil unless everything that has to stay is still in it.
    func confirmed(_ translation: String, language: String, words: GlossaryWords) -> String? {
        let text = Punctuation.tidied(translation, language: language)
        var rest = text
        for part in kept {
            guard let place = rest.range(of: part) else { return nil }
            rest.removeSubrange(place)
        }
        return words.translated(text).nonEmpty
    }
}

/// What the user wants to have translated in a certain way. A model is told about it. The system knows nothing of that, so these words
/// are kept away from it, and what the user has chosen takes their place in the end.
struct GlossaryWords: Sendable {
    /// All words of the glossary, to be kept.
    let terms: [TranslationTerm]
    private let entries: [(word: String, translation: String)]

    init(_ glossary: Glossary) {
        terms = glossary.entries.map { TranslationTerm(word: $0.word, translation: nil) }
        // The longer ones first, because others may be a part of them.
        entries = glossary.entries.compactMap { entry in entry.translation.map { (word: entry.word, translation: $0) } }
            .sorted { $0.word.count > $1.word.count }
    }

    /// Whether there is a word in a text that the user wants to have translated.
    func appear(in text: String) -> Bool { entries.contains { text.contains($0.word) } }

    /// With the user's words in place of the original ones, wherever these are whole words.
    func translated(_ text: String) -> String {
        guard appear(in: text) else { return text }
        var result = "", rest = text[...], last: Character?
        while let first = rest.first {
            let entry = entries.first { entry in
                guard rest.hasPrefix(entry.word) else { return false }
                return !Self.isJoined(last, entry.word.first) && !Self.isJoined(entry.word.last, rest.dropFirst(entry.word.count).first)
            }
            if let entry {
                result += entry.translation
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
