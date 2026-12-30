import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization

/// Has a model translate the texts of a picture. The core checks everything it says before anybody else gets to see it.
struct ModelTranslator: Sendable {
    /// What has come of it.
    struct Outcome: Sendable, Equatable {
        /// Nil when there is a translation for every block.
        var problem: ModelProblem?
        /// What the model does not accept, by its own words.
        var refused: Set<ModelWish> = []
        /// It did not accept something of this, and has not said what.
        var suspected: Set<ModelWish> = []
    }

    /// With more in one request the first translations come late, and models get careless towards the end.
    static let mostBlocks = 120, mostLetters = 6_000
    /// In seconds. Nobody wants to wait longer for a service to have time again.
    private static let patience = 10

    private let target: String
    private let glossary: [TranslationTerm]
    /// What the model is known not to accept.
    private let without: Set<ModelWish>
    private let connect: @Sendable () -> any ModelLine

    init(access: ModelAccess, target: String, glossary: Glossary, connect: @escaping @Sendable () -> ModelConnection) {
        self.init(target: target, glossary: glossary, without: Set(access.model.traits.without)) { ServiceLine(connect()) }
    }

    init(target: String, glossary: Glossary, without: Set<ModelWish> = [], connect: @escaping @Sendable () -> any ModelLine) {
        self.target = target
        self.glossary = glossary.entries.map { TranslationTerm(word: $0.word, translation: $0.translation) }
        self.without = without
        self.connect = connect
    }

    /// The blocks are those of `prepareTranslation`, with markers in their texts. `onItems` gets the translations as they come, in
    /// any order.
    func translate(
        _ blocks: [TranslationBlock], of picture: ModelPicture?, onItems: @escaping @Sendable ([TranslationItem]) async -> Void
    ) async -> Outcome {
        guard !blocks.isEmpty else { return Outcome() }
        let line = connect(), lessons = Lessons(without)
        defer { line.close() }
        let problem = await withTaskGroup(of: ModelProblem?.self) { group in
            var parts = Self.parts(of: blocks).makeIterator(), problem: ModelProblem?
            func begin() {
                guard let part = parts.next() else { return }
                group.addTask { await translate(part, picture?.image, over: line, lessons, onItems: onItems) }
            }
            for _ in 0..<line.mostRequests { begin() }
            for await result in group {
                if let result {
                    problem = problem ?? result
                    // The others would get the same answer.
                    if result.isGeneral { group.cancelAll() }
                }
                if problem?.isGeneral != true { begin() }
            }
            return problem
        }
        return lessons.outcome(problem)
    }

    // MARK: One request

    /// What a model has refused, for all requests of a translation.
    private final class Lessons: Sendable {
        private struct State {
            var without: Set<ModelWish>
            var outcome = Outcome()
        }

        private let state: Mutex<State>

        init(_ without: Set<ModelWish>) { state = Mutex(State(without: without)) }

        var without: Set<ModelWish> { state.withLock { $0.without } }

        func outcome(_ problem: ModelProblem?) -> Outcome {
            var outcome = state.withLock { $0.outcome }
            outcome.problem = problem
            return outcome
        }

        /// Returns whether there is a request that may suit the model better.
        func learn(from refusal: ModelRefusal) -> Bool {
            guard refusal.isAboutTheRequest, !refusal.wishes.isEmpty else { return false }
            state.withLock { state in
                if refusal.problem == .tooLarge, refusal.wishes.contains(.image) {
                    // This picture is, but the next one may not be.
                    state.without.insert(.image)
                } else if let complaint = refusal.complaint, refusal.wishes.contains(complaint) {
                    state.without.insert(complaint)
                    state.outcome.refused.insert(complaint)
                } else {
                    // The user gets a translation first. Who wants to know what it was can find out later.
                    state.without.formUnion(refusal.wishes)
                    state.outcome.suspected.formUnion(refusal.wishes)
                }
            }
            return true
        }
    }

    /// Asks again without what the service does not understand, after a moment if it has no time, and once more for what is missing.
    private func translate(
        _ blocks: [TranslationBlock], _ image: TranslationImage?, over line: any ModelLine, _ lessons: Lessons,
        onItems: @escaping @Sendable ([TranslationItem]) async -> Void
    ) async -> ModelProblem? {
        var open = blocks, hasWaited = false, hasRepeated = false
        while !Task.isCancelled {
            let job = TranslationJob(target: target, blocks: open, glossary: glossary, image: image), answer = line.answer(to: open)
            var problem: ModelProblem?, isBroken = false
            do {
                try await line.ask(job, without: lessons.without, answer, onItems: onItems)
            } catch {
                if lessons.learn(from: error) { continue }
                if !hasWaited, let seconds = Self.pause(after: error.problem) {
                    hasWaited = true
                    try? await Task.sleep(for: .seconds(seconds))
                    continue
                }
                if error.status != 0 { return error.problem }
                (problem, isBroken) = (error.problem, error.isBroken)
            }
            let last = answer.finish()
            if !last.isEmpty { await onItems(last) }
            let missing = Set(answer.missing())
            guard !missing.isEmpty else { return nil }
            problem = problem ?? answer.failure().map(ModelProblem.init) ?? .noAnswer
            // It makes no sense to ask again when nothing has come, unless there was simply no translation in it, or no end.
            guard !hasRepeated, missing.count < open.count || problem == .noAnswer || isBroken else { return problem }
            hasRepeated = true
            open.removeAll { !missing.contains($0.id) }
        }
        return .noAnswer
    }

    /// Seconds, nil when there is no point in waiting.
    private static func pause(after problem: ModelProblem) -> Int? {
        switch problem {
        case .tooManyRequests(let seconds): (seconds ?? 3) <= patience ? max(seconds ?? 3, 1) : nil
        case .overloaded: 2
        default: nil
        }
    }

    /// In reading order, each small enough for one request.
    static func parts(of blocks: [TranslationBlock]) -> [[TranslationBlock]] {
        var parts: [[TranslationBlock]] = [], letters = 0
        for block in blocks {
            let length = block.text.count
            if let last = parts.last, last.count < mostBlocks, letters + length <= mostLetters {
                parts[parts.count - 1].append(block)
                letters += length
            } else {
                parts.append([block])
                letters = length
            }
        }
        return parts
    }
}

extension ModelProblem {
    /// Every other request to the same service would come to the same end.
    fileprivate var isGeneral: Bool {
        switch self {
        case .badAddress, .noKey, .badKey, .noCredit, .unknownModel, .unreachable, .missing, .signedOut, .tooOld, .strange: true
        case .tooManyRequests, .overloaded, .tooLarge, .refused, .noAnswer, .other: false
        }
    }
}
