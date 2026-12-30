import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
@testable import ReaderKit

/// Has the system translate the texts of a scene. For a language that is not installed, a stand-in takes over that knows what these
/// texts mean and takes as long as the system does.
nonisolated final class SceneTranslator: WordTranslating, Sendable {
    private let phrases = Mutex<[Phrase]>([])
    private let missing = Mutex<Set<String>>([])

    /// From these the stand-in has translated.
    var missingLanguages: [String] { missing.withLock { $0.sorted() } }

    /// The next texts are from these.
    func expect(_ phrases: [Phrase]) { self.phrases.withLock { $0 = phrases } }

    func translate(
        _ texts: [NumberedText], from source: String, to target: String, onResult: @escaping @Sendable (NumberedText) async -> Void
    ) async -> TranslationProblem? {
        if !missing.withLock({ $0.contains(source) }) {
            switch await SystemTranslator().translate(texts, from: source, to: target, onResult: onResult) {
            case .missingLanguages?, .unsupported?: missing.withLock { _ = $0.insert(source) }
            case let problem: return problem
            }
        }
        // Measured with the system: 30 short texts take 0.4 seconds, and the first of them 0.3.
        let phrases = self.phrases.withLock { $0 }
        try? await Task.sleep(for: .milliseconds(300))
        for text in texts where !Task.isCancelled {
            try? await Task.sleep(for: .milliseconds(3))
            await onResult(NumberedText(id: text.id, text: Self.translation(of: text.text, from: source, to: target, among: phrases)))
        }
        return nil
    }

    // MARK: Stand-in

    private static func translation(of text: String, from source: String, to target: String, among phrases: [Phrase]) -> String {
        let pairs = pairs(in: text)
        let rated = phrases.map { phrase in (phrase: phrase, likeness: likeness(pairs, Self.pairs(in: phrase.text(in: source)))) }
        guard let best = rated.max(by: { $0.likeness < $1.likeness }), best.likeness > 0.4 else { return filler(for: text, in: target) }
        let translation = best.phrase.text(in: target)
        return text.contains("⟦") ? marked(translation, for: best.phrase.text(in: source)) : translation
    }

    /// Reading makes mistakes, so nobody can count on finding exactly the same text.
    private static func likeness(_ one: Set<String>, _ other: Set<String>) -> Double {
        2 * Double(one.intersection(other).count) / Double(max(one.count + other.count, 1))
    }

    /// Two letters each that follow each other.
    private static func pairs(in text: String) -> Set<String> {
        let letters = text.lowercased().filter { $0.isLetter || $0.isNumber }.map { String($0) }
        return letters.count < 2 ? Set(letters) : Set(zip(letters, letters.dropFirst()).map { $0 + $1 })
    }

    /// With markers in the same places as an engine would leave them.
    private static func marked(_ translation: String, for original: String) -> String {
        let block = TranslationBlock(id: 0, kind: .paragraph, text: original, maxChars: 0)
        guard case .text(_, let kept)? = prepareTranslation(blocks: [block], glossary: []).first else { return translation }
        var result = translation
        for (index, part) in kept.enumerated() {
            if let place = result.range(of: part) { result.replaceSubrange(place, with: "⟦\(index + 1)⟧") }
        }
        return result
    }

    /// About as long as a translation would be. It appears where something was translated that should have stayed as it is.
    private static func filler(for text: String, in target: String) -> String {
        let isDense = text.contains(where: \.isDense), sentence = target == "en" ? "Nobody knows what this text means. " : "沒有人知道這段文字是什麼意思，"
        let share = target == "en" ? (isDense ? 2.4 : 1) : (isDense ? 1 : 0.5), length = max(Int(Double(text.count) * share), 2)
        return String(String(repeating: sentence, count: length / sentence.count + 1).prefix(length))
    }
}
