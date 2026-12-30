import CoreGraphics
import CoreVideo
import Export
import Foundation
import IOSurface
import ScreenshotCore
import ScreenshotKit

/// One picture on its way into another language: what is known about it, and what the user has changed. Knows nothing about
/// windows.
final class PictureTranslation {
    /// A block in its new language.
    struct Words {
        var block: LetteredBlock
        /// Has the pictures of many blocks, and goes with the last one of them.
        var atlas: Bitmap
    }

    /// What the user has said about card numbers and keys in this picture.
    private enum Decision { case cover, stay }

    /// Far more than there is on any screen.
    private static let mostBlocks = 5000
    private static let longestText = 2000
    /// Whoever has to wait longer than this decides about it.
    private static let longestWait = 90
    private static let mostAttempts = 3

    let content: ImageContent
    private(set) var page: TranslationPage?
    private(set) var words: [Int: Words] = [:]
    /// Blocks that the user wants to see as they were.
    private(set) var restored: Set<Int> = []
    private(set) var status = TranslationStatus.reading {
        didSet { if status != oldValue { onStatus?() } }
    }
    /// Goes up with every change of what the picture shows.
    private(set) var edition = 0

    /// The texts of the picture are known.
    var onPage: (() -> Void)?
    /// These blocks have other words, or none any more. In the order people read them.
    var onWords: (([Int]) -> Void)?
    var onStatus: (() -> Void)?

    private let apps: [String]
    private let preferences: Preferences
    private let planner: any TranslationPlanning
    private let client: any Translating
    private var model = TranslationPlan.Model.unwanted
    /// What the last job has asked a model for, without the key.
    private var asked: (way: TranslationWay, options: ModelOptions)?
    /// The language that the user has chosen for this picture.
    private var chosen: String?
    private var decision: Decision?
    /// Words in a language that is not wanted any more. They stay until there are others.
    private var stale: Set<Int> = []
    /// What this Mac says about blocks that a model has translated already and is looking at once more.
    private var held: [Int: Words] = [:]
    private var isAskingModel = false
    /// How the last job has ended. What happens to a single block only covers it for a while.
    private var conclusion = TranslationStatus.done(nil)
    private var attempts = 0
    private var work: Task<Void, Never>?
    private var patience: Task<Void, Never>?
    private var writing: [Int: Task<Void, Never>] = [:]

    /// `apps` are the bundle identifiers of those that the picture shows, the most important one first.
    init(_ content: ImageContent, apps: [String], preferences: Preferences, planner: any TranslationPlanning, client: any Translating) {
        self.content = content
        self.apps = apps
        self.preferences = preferences
        self.planner = planner
        self.client = client
    }

    // MARK: What there is

    /// Pixels.
    var size: CGSize { CGSize(width: content.region.width, height: content.region.height) }

    func block(_ id: Int) -> PageBlock? { page?.blocks.first { $0.id == id } }

    /// What is written in the place of a block at the moment.
    func words(for block: PageBlock) -> String {
        restored.contains(block.id) ? block.text : words[block.id]?.block.text ?? block.text
    }

    /// BCP 47: the language that the picture is translated into, or will be.
    var target: String { page?.target ?? chosen ?? TranslationLanguages.target(preferences) }

    /// Everything as one text: the translations, and what had to stay as it was.
    var text: String { TranslatedText.joined((page?.blocks ?? []).map { (block: $0, words: words(for: $0)) }) }

    /// A model that is ready, but has not translated what there is to see.
    var idleModel: ModelSource? {
        guard case .used(let source) = model, page?.blocks.isEmpty == false, !status.isBusy, status != .done(source) else { return nil }
        return source
    }

    /// Makes the picture with everything that is in it at this moment. Needs nothing of this object any more.
    func composer() -> @Sendable () async throws -> ImageContent {
        let content = content
        let shown = (page?.blocks ?? []).compactMap { block in restored.contains(block.id) ? nil : words[block.id] }
        let patches = shown.filter { !$0.block.area.isEmpty }.map {
            TranslatedPicture.Patch(atlas: $0.atlas, place: $0.block.place, area: $0.block.area)
        }
        return { try await TranslatedPicture.make(content, patches) }
    }

    // MARK: What the user wants

    /// Begins, or begins again with what the preferences say by now. A picture is only read once.
    func start() { run(job()) }

    /// Another language, which the preferences remember.
    func translate(into tag: String) {
        chosen = tag
        preferences[Key.translateTarget] = tag
        LanguageMenu.remember(tag, preferences)
        page?.target = tag
        outdate()
        start()
    }

    /// Asks the model about what this Mac has translated already.
    func refine() { run(job(onlyModel: true)) }

    /// Forgets that the user wanted to keep this picture here.
    func refineAfterAll() {
        if decision == .stay { decision = nil }
        attempts = 0
        refine()
    }

    /// The model gets everything but the card numbers and keys.
    func cover() {
        decision = .cover
        refine()
    }

    /// The model gets nothing, whatever else happens to this picture.
    func stay() {
        decision = .stay
        conclude(.done(nil))
    }

    func retry() {
        attempts = 0
        if case .notice(.model(_, _)) = status { refine() } else { start() }
    }

    /// Translates a word in a certain way from now on, here and everywhere else. False when there is no room for it.
    func learn(_ entry: Glossary.Entry) -> Bool {
        var glossary = preferences[Key.glossary]
        guard glossary.set(entry) else { return false }
        preferences[Key.glossary] = glossary
        start()
        return true
    }

    /// Shows the original of a single block, or its translation again.
    func restore(_ id: Int, _ isRestored: Bool) {
        guard isRestored != restored.contains(id) else { return }
        if isRestored { restored.insert(id) } else { restored.remove(id) }
        changed([id])
    }

    /// Puts words of the user into the picture. Without any, the original comes back.
    func write(_ text: String, into id: Int) {
        let text = String(text.trimmingCharacters(in: .whitespacesAndNewlines).prefix(Self.longestText))
        guard let page, block(id) != nil else { return }
        if status == .notice(.unwritten) { status = conclusion }
        guard !text.isEmpty else {
            restored.insert(id)
            return changed([id])
        }
        let region = CGRect(x: content.region.x, y: content.region.y, width: content.region.width, height: content.region.height)
        let job = LetterJob(region: region, scale: content.scale, page: page, texts: [id: text])
        writing[id]?.cancel()
        writing[id] = Task { [weak self, client, content] in
            do {
                let (atlas, blocks) = try await client.letter(content.picture, job: job)
                if !Task.isCancelled { self?.written(blocks, in: atlas, for: id) }
            } catch {
                guard !(error is CancellationError), !Task.isCancelled, let self else { return }
                writing[id] = nil
                status = .notice(.unwritten)
            }
        }
    }

    /// Nothing goes on after this, and all pictures are gone.
    func close() {
        stop()
        writing.values.forEach { $0.cancel() }
        writing = [:]
        (onPage, onWords, onStatus) = (nil, nil, nil)
        (words, held, page) = ([:], [:], nil)
    }

    // MARK: Working

    /// Everything for the next job as the preferences have it at this moment. It must not be kept, because the key of the
    /// model is in it.
    private func job(onlyModel: Bool = false) -> TranslateJob {
        let plan = plan()
        model = plan.model
        var job = plan.job
        if let chosen {
            job.target = chosen
            job.second = chosen
        }
        // The user may have chosen another language in the settings since the last job.
        let isStillWanted = page.map { [job.target, job.second].contains($0.target) } ?? false
        if page != nil, !isStillWanted { outdate() }
        if decision == .stay { (job.model, job.assistant) = (nil, nil) }
        asked = job.model.map { ($0.way, $0.options) }
        job.finished = finished([.user])
        if decision == .cover { job.secrets = .cover }
        job.page = page
        job.onlyModel = onlyModel && isStillWanted && job.isRefined
        if job.onlyModel { job.lettered = lettered }
        return job
    }

    /// All words are in a language that is not wanted any more. Those on their way are stopped, and whoever waits for them is told.
    private func outdate() {
        let late = Set(writing.keys)
        writing.values.forEach { $0.cancel() }
        writing = [:]
        stale = Set(words.keys)
        restored = []
        changed(late)
    }

    /// The blocks whose words are in the picture already and not cut off.
    private var lettered: [Int] {
        words.filter { !$0.value.block.isTruncated && !stale.contains($0.key) && !restored.contains($0.key) }.keys.sorted()
    }

    /// The blocks that somebody of these has translated, into the language that is wanted now.
    private func finished(_ origins: Set<LetteredBlock.Origin>) -> [Int] {
        words.filter { origins.contains($0.value.block.origin) && !stale.contains($0.key) }.keys.sorted()
    }

    /// The strictest one: a single app that is none of a model's business is enough.
    private func plan() -> TranslationPlan {
        var plan: TranslationPlan?
        for app in apps {
            let next = planner.plan(for: content, app: app)
            if next.model == .excluded { return next }
            plan = plan ?? next
        }
        return plan ?? planner.plan(for: content, app: nil)
    }

    private func run(_ job: TranslateJob) {
        stop()
        held = [:]
        isAskingModel = job.isRefined
        if job.onlyModel, case .used(let source) = model {
            status = .refining(source)
        } else {
            status = job.page == nil ? .reading : .translating
        }
        let steps = client.steps(content.picture, job)
        work = Task { [weak self] in
            for await step in steps {
                guard !Task.isCancelled else { return }
                self?.take(step)
            }
        }
        patience = Task { [weak self] in
            guard (try? await Task.sleep(for: .seconds(3))) != nil else { return }
            if self?.status == .reading { self?.status = .preparing }
        }
    }

    private func stop() {
        work?.cancel()
        patience?.cancel()
        (work, patience) = (nil, nil)
    }

    private func take(_ step: TranslationStep) {
        switch step {
        case .event(.page(let page)): show(page)
        case .event(.lettered(let atlas, let blocks)): add(blocks, from: atlas)
        case .event(.refining): if case .used(let source) = model { status = .refining(source) }
        case .ended(let outcome): end(with: outcome)
        case .failed: end(with: nil)
        }
    }

    private func show(_ new: TranslationPage) {
        let page = sound(new), open = Set(page.blocks.filter { !$0.isKept }.map(\.id))
        // Which of the two languages it is depends on the text as well.
        if let last = self.page, last.target != page.target { outdate() }
        self.page = page
        if status == .reading || status == .preparing { status = .translating }
        onPage?()
        // What stays as it is by now has no translation any more, unless it was the user who wrote it.
        drop(words.filter { !open.contains($0.key) && $0.value.block.origin != .user }.map(\.key))
    }

    private func add(_ blocks: [LetteredBlock], from atlas: Bitmap) {
        guard isSound(atlas) else { return }
        let known = Set((page?.blocks ?? []).map(\.id))
        var new: Set<Int> = []
        for block in blocks where known.contains(block.id) && isSound(block, in: atlas) {
            let origin = stale.contains(block.id) ? nil : words[block.id]?.block.origin
            // Nothing that comes later is better than what the user has written.
            if origin == .user { continue }
            if origin == .model, block.origin == .system, isAskingModel {
                held[block.id] = Words(block: block, atlas: atlas)
                continue
            }
            words[block.id] = Words(block: block, atlas: atlas)
            held[block.id] = nil
            stale.remove(block.id)
            new.insert(block.id)
        }
        changed(new)
    }

    private func written(_ blocks: [LetteredBlock], in atlas: Bitmap, for id: Int) {
        writing[id] = nil
        guard isSound(atlas), var block = blocks.first(where: { $0.id == id }), isSound(block, in: atlas) else {
            status = .notice(.unwritten)
            return
        }
        block.origin = .user
        words[id] = Words(block: block, atlas: atlas)
        held[id] = nil
        stale.remove(id)
        restored.remove(id)
        changed([id])
    }

    private func end(with outcome: TranslationOutcome?) {
        stop()
        // The model has not found anything better for these.
        let last = held
        held = [:]
        words.merge(last) { $1 }
        changed(Set(last.keys))
        drop(Array(stale))
        stale = []
        guard let outcome else { return conclude(.notice(.failed)) }
        if outcome.modelProblem == nil { remember(outcome.refused) }
        if case .tooManyRequests(let seconds?)? = outcome.modelProblem, case .used(let source) = model, seconds <= Self.longestWait,
           attempts < Self.mostAttempts {
            attempts += 1
            return wait(seconds: max(seconds, 1), for: source)
        }
        conclude(TranslationStatus.ended(outcome, model))
    }

    /// The model gets no more requests with what it does not accept, because each of them would come back.
    private func remember(_ refused: [ModelWish]) {
        guard !refused.isEmpty, case .used(.service(let service)) = model, let asked else { return }
        // The user may have chosen something else in the meantime, of which nobody knows yet.
        var now = ModelAccess(service, preferences)
        guard now.way == asked.way, now.options == asked.options else { return }
        now.model.traits.refuse(refused)
        preferences[Key.model(of: service)] = now.model
    }

    private func conclude(_ new: TranslationStatus) {
        conclusion = new
        status = new
    }

    /// The model wants to be left alone for a while. Then it goes on by itself.
    private func wait(seconds: Int, for source: ModelSource) {
        status = .waiting(source, seconds: seconds)
        work = Task { [weak self] in
            for left in (0..<seconds).reversed() {
                guard (try? await Task.sleep(for: .seconds(1))) != nil else { return }
                if left > 0 { self?.status = .waiting(source, seconds: left) }
            }
            self?.goOn()
        }
    }

    /// Nobody pays twice for what is there already.
    private func goOn() {
        var job = job(onlyModel: true)
        job.finished = finished([.model, .user])
        run(job)
    }

    private func drop(_ ids: [Int]) {
        for id in ids {
            words[id] = nil
            restored.remove(id)
        }
        changed(Set(ids))
    }

    private func changed(_ ids: Set<Int>) {
        guard !ids.isEmpty, let page else { return }
        edition += 1
        onWords?(page.blocks.map(\.id).filter { ids.contains($0) })
    }

    // MARK: Checking

    // Whoever reads pictures from anywhere could be made to answer with anything. Nothing of that may do harm here.

    private func sound(_ page: TranslationPage) -> TranslationPage {
        let whole = CGRect(origin: .zero, size: size).insetBy(dx: -2, dy: -2)
        var page = page, known: Set<Int> = [], blocks: [PageBlock] = []
        for var block in page.blocks.prefix(Self.mostBlocks) where whole.holds(block.area) && known.insert(block.id).inserted {
            block.lines = block.lines.filter { whole.holds($0) }
            blocks.append(block)
        }
        page.blocks = blocks
        return page
    }

    private func isSound(_ atlas: Bitmap) -> Bool {
        let surface = atlas.surface
        return surface.pixelFormat == kCVPixelFormatType_32BGRA && surface.planeCount == 0 && surface.bytesPerRow >= surface.width * 4
    }

    private func isSound(_ block: LetteredBlock, in atlas: Bitmap) -> Bool {
        guard block.text.utf16.count <= 4 * Self.longestText else { return false }
        if block.area.isEmpty { return true }
        return CGRect(origin: .zero, size: size).holds(block.area) && CGRect(origin: .zero, size: atlas.size).holds(block.place)
            && block.area.size == block.place.size
    }
}

private extension CGRect {
    /// Unlike `contains`, this is false for whatever is no real rectangle.
    nonisolated func holds(_ other: CGRect) -> Bool {
        other.minX >= minX && other.minY >= minY && other.maxX <= maxX && other.maxY <= maxY
    }
}
