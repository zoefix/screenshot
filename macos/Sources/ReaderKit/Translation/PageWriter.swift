import CoreGraphics
import Lettering
import ScreenshotCore
import ScreenshotKit

/// A finished translation of a block, and who it comes from.
struct Wording: Sendable, Equatable {
    let id: Int
    let text: String
    let origin: LetteredBlock.Origin
}

/// Writes translations into the picture as they come: those that arrive within a moment together, in the order of the page.
actor PageWriter {
    private struct Written {
        let text: String
        let origin: LetteredBlock.Origin
        let isTruncated: Bool
    }

    /// What comes within this time is written together.
    private static let patience = Duration.milliseconds(100)

    private let originals: [Int: String]
    /// The blocks whose complete words are in the picture since an earlier job. Nil when there was none, so that there are only originals.
    private let lettered: Set<Int>?
    private let onEvent: @Sendable (TranslationEvent) -> Void
    /// Nil until everything is measured and the originals are gone.
    private var scribe: Scribe?
    private var waiting: [Int: Wording] = [:]
    private var written: [Int: Written] = [:]
    /// Words of a model that do not fit.
    private var tooLong: [Int: Wording] = [:]
    /// What this Mac has said about blocks for which a model has found words as well. Needed only if those do not fit.
    private var spare: [Int: Wording] = [:]
    private let arrivals: AsyncStream<Void>
    private let arrival: AsyncStream<Void>.Continuation
    /// Ends as soon as there is a scribe.
    private let preparation: AsyncStream<Void>
    private let beginning: AsyncStream<Void>.Continuation

    init(_ page: TranslationPage, lettered: Set<Int>? = nil, onEvent: @escaping @Sendable (TranslationEvent) -> Void) {
        originals = Dictionary(uniqueKeysWithValues: page.blocks.map { ($0.id, $0.text) })
        self.lettered = lettered
        self.onEvent = onEvent
        (arrivals, arrival) = AsyncStream.makeStream(of: Void.self, bufferingPolicy: .bufferingNewest(1))
        (preparation, beginning) = AsyncStream.makeStream(of: Void.self)
    }

    /// Takes translations at any time. Those of a model are better than all others, whichever come first.
    func write(_ wordings: [Wording]) {
        for wording in wordings {
            let other = waiting[wording.id], isFromModel = wording.origin == .model
            if !isFromModel, other?.origin == .model || written[wording.id]?.origin == .model {
                spare[wording.id] = wording
                continue
            }
            if isFromModel, let other, other.origin != .model { spare[wording.id] = other }
            waiting[wording.id] = wording
        }
        if !waiting.isEmpty { arrival.yield() }
    }

    /// From here on translations appear. Those that are waiting do so at once.
    func begin(with scribe: Scribe) {
        self.scribe = scribe
        beginning.finish()
        flush()
    }

    /// Returns when that has happened, or when nobody needs it any more. Before that, nobody knows which words fit.
    func waitForBeginning() async { for await _ in preparation {} }

    /// Writes what arrives, a moment later. Ends with `finish` or with its task.
    func run() async {
        for await _ in arrivals {
            try? await Task.sleep(for: Self.patience)
            if !Task.isCancelled { flush() }
        }
    }

    func finish() {
        arrival.finish()
        beginning.finish()
    }

    /// Writes everything that is there. When the last word is spoken, that includes what does not fit, unless something else does.
    func flush(isLast: Bool = false) {
        guard let scribe else { return }
        var wordings = waiting
        waiting = [:]
        if isLast {
            wordings.merge(tooLong) { newer, _ in newer }
            tooLong = [:]
        }
        // What a model wants to leave as it is stays so, whatever this Mac says about it later.
        for wording in wordings.values where wording.origin == .model && written[wording.id] == nil && !isNew(wording) {
            written[wording.id] = Written(text: wording.text, origin: .model, isTruncated: false)
        }
        let news = wordings.values.filter { isNew($0) }.sorted { $0.id < $1.id }
        guard !news.isEmpty else { return }
        var drafts = drafts(of: news)

        // Words of a model that end in the middle are no improvement on others. Maybe it finds shorter ones.
        for draft in drafts where draft.wording.origin == .model {
            tooLong[draft.id] = draft.typeset?.isTruncated == true ? draft.wording : nil
        }
        let others = tooLong.keys.filter { written[$0] == nil }.compactMap { spare.removeValue(forKey: $0) }
        let covered = (lettered ?? []).union(others.map(\.id) + written.filter { !$0.value.isTruncated }.map(\.key))
        drafts.removeAll { tooLong[$0.id] == $0.wording && (!isLast || covered.contains($0.id)) }
        drafts += self.drafts(of: others)
        for draft in drafts {
            written[draft.id] = Written(
                text: draft.wording.text, origin: draft.wording.origin, isTruncated: draft.typeset?.isTruncated ?? false)
        }
        for (atlas, blocks) in scribe.pictures(of: drafts) { onEvent(.lettered(atlas, blocks)) }
    }

    /// A block whose text does not change gets no new picture. After an earlier job nobody here knows what there is in its place, not even
    /// whether that is still the original.
    private func isNew(_ wording: Wording) -> Bool {
        if let written = written[wording.id] { return wording.text != written.text }
        return lettered != nil || wording.text != originals[wording.id]
    }

    /// Where the original is right after all it comes back as it was, without a picture over it.
    private func drafts(of wordings: [Wording]) -> [Scribe.Draft] {
        let isTranslated = { [originals] (wording: Wording) in wording.text != originals[wording.id] }
        let drafts = scribe?.drafts(of: wordings.filter(isTranslated)) ?? []
        return drafts + wordings.filter { !isTranslated($0) }.map { Scribe.Draft(wording: $0, typeset: nil) }
    }

    /// The blocks for which a model has found words that do not fit.
    var blocksToShorten: [Int] { tooLong.keys.sorted() }
}
