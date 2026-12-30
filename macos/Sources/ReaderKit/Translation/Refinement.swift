import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// What asks a model. Tests have one of their own.
protocol TextRefining: Sendable {
    /// The blocks have markers in their texts. `onItems` gets the translations as they come, in any order. Returns what has gone wrong,
    /// and nil when there is a translation for every block.
    func translate(
        _ blocks: [TranslationBlock], of picture: ModelPicture?, onItems: @escaping @Sendable ([TranslationItem]) async -> Void
    ) async -> ModelProblem?
}

extension ModelTranslator: TextRefining {}

/// Has a model find better words than this Mac, which it can do because it sees the picture as well.
struct Refinement: Sendable {
    /// What the model may get to see.
    struct Material: Sendable {
        let blocks: [PageBlock]
        /// What has to be covered in the picture, in pixels of the region.
        let covered: [CGRect]
    }

    /// Of what fits, for the second attempt with a translation that was too long.
    private static let shorter = 0.7

    let model: any TextRefining
    let target: String
    /// Words that stay as they are. The model is told about all others.
    let terms: [TranslationTerm]

    /// Nil when there are card numbers or keys and the user has not agreed yet. Nothing of them leaves this Mac either way.
    static func material(
        of page: TranslationPage, contacts: [CGRect], secrets: TranslateJob.SecretPolicy, isOnThisMac: Bool
    ) -> Material? {
        let confidential = isOnThisMac ? [] : page.secrets.flatMap(\.areas)
        guard confidential.isEmpty || secrets == .cover else { return nil }
        let blocks = page.blocks.filter { block in
            // The dictionary knows better how Chinese is written the other way.
            guard !block.isKept, !OnThisMac.isDictionaryEnough(from: block.language, to: page.target) else { return false }
            return !([block.area] + block.lines).contains { line in confidential.contains { $0.intersects(line) } }
        }
        return Material(blocks: blocks, covered: confidential + contacts)
    }

    /// Hands every translation to the writer as soon as it is there. Returns what has gone wrong, and nil when there is one for each.
    func run(_ material: Material, picture: ModelPicture?, layout: PageLayout, writer: PageWriter) async -> ModelProblem? {
        let passages = Passage.all(of: material.blocks, terms: terms).compactMap(\.self)
        let requests = passages.map { passage in
            TranslationBlock(
                id: UInt32(clamping: passage.id), kind: passage.kind.core, text: passage.marked,
                maxChars: UInt32(clamping: layout.capacity(of: passage.id)))
        }
        let known = Dictionary(uniqueKeysWithValues: passages.map { ($0.id, $0) }), target = self.target
        let take: @Sendable ([TranslationItem]) async -> Void = { items in
            await writer.write(items.compactMap { item in
                known[Int(item.id)]?.restored(from: item.text, language: target).map { Wording(id: Int(item.id), text: $0, origin: .model) }
            })
        }
        let problem = await model.translate(requests, of: picture, onItems: take)
        await writer.waitForBeginning()
        guard !Task.isCancelled else { return problem }
        await writer.flush()
        let long = Set(await writer.blocksToShorten)
        if !long.isEmpty {
            let again = requests.filter { long.contains(Int($0.id)) }.map { request in
                var request = request
                request.maxChars = max(1, UInt32(Double(request.maxChars) * Self.shorter))
                return request
            }
            _ = await model.translate(again, of: picture, onItems: take)
        }
        return problem
    }
}
