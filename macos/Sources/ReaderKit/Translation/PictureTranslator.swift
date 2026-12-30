import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// From a picture to its translation: reads the texts, has them translated, takes the originals off and writes the translations in
/// their place.
public struct PictureTranslator: Translating {
    /// Who is asked for better words.
    enum Source: Sendable {
        case model(ModelAccess)
        case assistant(AssistantLine)

        /// Nothing leaves this Mac. An assistant only runs on it, and thinks somewhere else.
        var isOnThisMac: Bool { if case .model(let access) = self { access.isOnThisMac } else { false } }

        /// An assistant says for itself whether it does.
        var takesPicture: Bool { if case .model(let access) = self { access.options.sendsPicture && access.model.traits.maySee } else { true } }
    }

    /// What asks a source for translations into a language. The last one gets to know for how many seconds nothing may happen.
    typealias Refiner = @Sendable (
        _ source: Source, _ target: String, _ glossary: Glossary, _ onWait: @escaping @Sendable (Double) -> Void
    ) -> any TextRefining

    private let words: any WordTranslating
    private let refiner: Refiner

    public init(words: any WordTranslating = SystemTranslator()) {
        self.init(words: words) { source, target, glossary, onWait in
            switch source {
            case .model(let access):
                ModelTranslator(access: access, target: target, glossary: glossary) { ModelConnection(access, onWait: onWait) }
            case .assistant(let line): ModelTranslator(target: target, glossary: glossary) { line }
            }
        }
    }

    init(words: any WordTranslating, refiner: @escaping Refiner) {
        self.words = words
        self.refiner = refiner
    }

    public func translate(
        _ picture: Bitmap, job: TranslateJob, onEvent: @escaping @Sendable (TranslationEvent) -> Void
    ) async throws -> TranslationOutcome {
        try await translate(picture, job: job, assistant: nil, onEvent: onEvent, onProgress: {}, onWait: { _ in }, onWaiting: {})
    }

    /// `assistant` leads to that of the job. `onProgress` is called from time to time, `onWait` with the seconds for which a model may
    /// be silent, and `onWaiting` when there is nothing left to do but to wait for one.
    func translate(
        _ picture: Bitmap, job: TranslateJob, assistant: AssistantLine?, onEvent: @escaping @Sendable (TranslationEvent) -> Void,
        onProgress: @escaping @Sendable () -> Void, onWait: @escaping @Sendable (Double) -> Void, onWaiting: @Sendable () -> Void
    ) async throws -> TranslationOutcome {
        let checked = try CheckedTranslation(job, of: picture.surface), region = checked.picture.region
        let (page, contacts) = try await self.page(of: checked, job: job, onProgress: onProgress)
        try Task.checkCancellation()
        onEvent(.page(page))
        let open = page.blocks.filter { !$0.isKept }
        guard !open.isEmpty else { return TranslationOutcome(problem: page.blocks.isEmpty ? .noText : .nothingToDo) }

        let source = assistant.map(Source.assistant) ?? checked.model.map(Source.model)
        let material = source.flatMap { source in
            Refinement.material(
                of: page, contacts: contacts, secrets: job.secrets, finished: Set(job.finished), isOnThisMac: source.isOnThisMac)
        }
        var outcome = TranslationOutcome(secrets: source != nil && material == nil ? page.secrets.count : 0)
        let writer = PageWriter(page, onEvent: onEvent)
        async let isWritten: Void = writer.run()
        // The system may begin while everything is still being measured.
        let here = OnThisMac(words: words, target: page.target, glossary: GlossaryWords(job.glossary))
        async let problem = here.translate(job.onlyModel ? [] : open) { await writer.write($0) }

        let layout = try await PageLayout.measure(page, on: picture, region: region, scale: checked.picture.scale)
        async let refined = refine(
            material, source, glossary: job.glossary, layout, writer, on: picture, checked, onEvent: onEvent, onWait: onWait)
        let gone = open.filter { layout.blocks[$0.id] != nil }
        let erased = try await ErasedPage.make(gone, among: gone, on: picture, region: region, scale: checked.picture.scale)
        await writer.begin(with: Scribe(layout: layout, erased: erased, region: region, colorSpace: picture.colorSpace))
        onProgress()

        outcome.problem = await problem
        await writer.flush()
        onWaiting()
        let refinement = await refined
        outcome.isRefined = refinement.map { $0.problem == nil } ?? false
        outcome.modelProblem = refinement?.problem
        outcome.refused = refinement.map { $0.refused.sorted { $0.rawValue < $1.rawValue } } ?? []
        await writer.flush(isLast: true)
        await writer.finish()
        await isWritten
        try Task.checkCancellation()
        return outcome
    }

    /// Reads the picture, unless somebody has done so before.
    private func page(
        of checked: CheckedTranslation, job: TranslateJob, onProgress: @escaping @Sendable () -> Void
    ) async throws -> (page: TranslationPage, contacts: [CGRect]) {
        let maker = PageMaker(target: job.target, second: job.second, source: job.source, glossary: job.glossary)
        if let known = checked.page {
            let page = maker.page(from: known)
            return (page, PageMaker.contacts(on: page))
        }
        let findings = try await ImageReader.findings(in: checked.picture, withCodes: false, withSecrets: true, progress: onProgress)
        return (maker.page(of: findings), findings.secrets.filter { !$0.kind.isConfidential }.flatMap(\.areas))
    }

    private func refine(
        _ material: Refinement.Material?, _ source: Source?, glossary: Glossary, _ layout: PageLayout, _ writer: PageWriter,
        on picture: Bitmap, _ checked: CheckedTranslation, onEvent: @Sendable (TranslationEvent) -> Void,
        onWait: @escaping @Sendable (Double) -> Void
    ) async -> ModelTranslator.Outcome? {
        guard let source, let material, !material.blocks.isEmpty else { return nil }
        let terms = glossary.entries.map { TranslationTerm(word: $0.word, translation: $0.translation) }
        let refinement = Refinement(model: refiner(source, layout.target, glossary, onWait), target: layout.target, terms: terms)
        let copy = source.takesPicture
            ? ModelPicture(picture.surface, region: checked.picture.region, scale: checked.picture.scale, covering: material.covered) : nil
        guard !Task.isCancelled else { return nil }
        onEvent(.refining)
        let outcome = await refinement.run(material, picture: copy, layout: layout, writer: writer)
        return Task.isCancelled ? nil : outcome
    }

    // MARK: Texts of the user

    public func letter(_ picture: Bitmap, job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock]) {
        let checked = try CheckedTranslation(job, of: picture.surface), region = checked.picture.region, scale = checked.picture.scale
        let chosen = job.page.blocks.filter { job.texts[$0.id] != nil }, open = job.page.blocks.filter { !$0.isKept || job.texts[$0.id] != nil }
        let layout = try await PageLayout.measure(job.page, on: picture, region: region, scale: scale, wanted: Set(chosen.map(\.id)))
        let erased = try await ErasedPage.make(
            chosen.filter { layout.blocks[$0.id] != nil }, among: open.filter { layout.blocks[$0.id] != nil }, on: picture, region: region,
            scale: scale)
        var scribe = Scribe(layout: layout, erased: erased, region: region, colorSpace: picture.colorSpace)
        let drafts = scribe.drafts(of: chosen.map { Wording(id: $0.id, text: job.texts[$0.id] ?? $0.text, origin: .user) })
        // More than one atlas would mean that a few words are larger than any screen.
        guard let drawn = scribe.pictures(of: drafts).first ?? Self.nothing(colorSpace: picture.colorSpace) else { throw ReaderError.failed }
        return drawn
    }

    private static func nothing(colorSpace: CGColorSpace) -> (atlas: Bitmap, blocks: [LetteredBlock])? {
        Bitmap(width: 1, height: 1, colorSpace: colorSpace).map { (atlas: $0, blocks: []) }
    }
}
