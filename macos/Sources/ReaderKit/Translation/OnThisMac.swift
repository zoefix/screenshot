import ScreenshotCore
import ScreenshotKit

/// What this Mac translates by itself: from one way of writing Chinese to the other with a dictionary, everything else with the system.
struct OnThisMac: Sendable {
    let words: any WordTranslating
    let target: String
    let glossary: GlossaryWords

    /// Hands every translation on as soon as it is there. Returns why there are not all of them.
    func translate(_ blocks: [PageBlock], onResult: @escaping @Sendable ([Wording]) async -> Void) async -> TranslationProblem? {
        guard !blocks.isEmpty else { return nil }
        var known: [Wording] = [], groups: [String: [Passage]] = [:]
        for (block, passage) in zip(blocks, Passage.all(of: blocks, terms: glossary.terms)) {
            guard let passage else {
                // There are only words in it for which the user has given a translation.
                known.append(Wording(id: block.id, text: glossary.translated(kept: block.text), origin: .dictionary))
                continue
            }
            guard let language = block.language else { continue }
            if let text = Self.converted(passage.marked, from: language, to: target).flatMap({ passage.completed($0, words: glossary) }) {
                known.append(Wording(id: block.id, text: text, origin: .dictionary))
            } else {
                groups[language, default: []].append(passage)
            }
        }
        if !known.isEmpty { await onResult(known) }

        // Several languages at once are no faster. The one with the most text comes first.
        let amounts = groups.mapValues { passages in passages.reduce(0) { $0 + $1.plain.count } }
        var problem: TranslationProblem?, count = known.count
        for (language, _) in amounts.sorted(by: { ($0.value, $1.key) > ($1.value, $0.key) }) where !Task.isCancelled {
            let result = await translate(groups[language] ?? [], from: language, onResult: onResult)
            count += result.count
            // The user can do something about missing languages, so they are what has to be told.
            if case .missingLanguages? = result.problem { problem = result.problem } else { problem = problem ?? result.problem }
        }
        if problem == nil, count == 0 { return blocks.contains { $0.language != nil } ? .failed : .nothingToDo }
        return problem
    }

    private func translate(
        _ passages: [Passage], from language: String, onResult: @escaping @Sendable ([Wording]) async -> Void
    ) async -> (problem: TranslationProblem?, count: Int) {
        let open = OpenPassages(passages), target = self.target, glossary = self.glossary
        let texts = passages.map { NumberedText(id: $0.id, text: $0.marked) }
        let problem = await words.translate(texts, from: language, to: target) { result in
            guard let passage = await open[result.id], let text = passage.restored(from: result.text, language: target, words: glossary),
                  await open.close(result.id) else { return }
            await onResult([Wording(id: result.id, text: text, origin: .system)])
        }
        // Where a marker got lost, the plain words may still come through.
        let lost = await open.all.filter { !$0.kept.isEmpty }
        if problem == nil, !lost.isEmpty, !Task.isCancelled {
            _ = await words.translate(lost.map { NumberedText(id: $0.id, text: $0.plain) }, from: language, to: target) { result in
                guard let passage = await open[result.id], let text = passage.confirmed(result.text, language: target, words: glossary),
                      await open.close(result.id) else { return }
                await onResult([Wording(id: result.id, text: text, origin: .system)])
            }
        }
        let left = await open.all.count
        return (problem, passages.count - left)
    }

    /// The system does not translate between the two ways of writing Chinese, and nobody has to.
    static func isDictionaryEnough(from source: String?, to target: String) -> Bool {
        guard let source else { return false }
        return isChinese(source) && isChinese(target) && !isSameLanguage(one: source, other: target)
    }

    private static func converted(_ text: String, from source: String, to target: String) -> String? {
        guard isDictionaryEnough(from: source, to: target) else { return nil }
        let isTraditional = isSameLanguage(one: target, other: "zh-Hant")
        return isTraditional ? Punctuation.quoted(toTraditional(text: text), language: target) : toSimplified(text: text)
    }

    private static func isChinese(_ language: String) -> Bool {
        isSameLanguage(one: language, other: "zh-Hant") || isSameLanguage(one: language, other: "zh-Hans")
    }
}

/// The passages that have no translation yet.
private actor OpenPassages {
    private var passages: [Int: Passage]

    init(_ passages: [Passage]) { self.passages = Dictionary(uniqueKeysWithValues: passages.map { ($0.id, $0) }) }

    var all: [Passage] { passages.values.sorted { $0.id < $1.id } }

    subscript(id: Int) -> Passage? { passages[id] }

    /// Whether it was still open. An engine might say something twice.
    func close(_ id: Int) -> Bool { passages.removeValue(forKey: id) != nil }
}
