import Foundation
import ScreenshotCore
import ScreenshotKit

/// Has a model translate the texts of a picture. The core checks everything it says before anybody else gets to see it.
struct ModelTranslator: Sendable {
    /// With more in one request the first translations come late, and models get careless towards the end.
    static let mostBlocks = 120, mostLetters = 6_000
    private static let mostRequests = 3
    /// In seconds. Nobody wants to wait longer for a service to have time again.
    private static let patience = 10

    private let access: ModelAccess
    private let target: String
    private let glossary: [TranslationTerm]
    private let connect: @Sendable () -> ModelConnection

    init(access: ModelAccess, target: String, glossary: Glossary) {
        self.init(access: access, target: target, glossary: glossary) { ModelConnection(access) }
    }

    /// Tests bring a connection of their own.
    init(access: ModelAccess, target: String, glossary: Glossary, connect: @escaping @Sendable () -> ModelConnection) {
        self.access = access
        self.target = target
        self.glossary = glossary.entries.map { TranslationTerm(word: $0.word, translation: $0.translation) }
        self.connect = connect
    }

    /// The blocks are those of `prepareTranslation`, with markers in their texts. `onItems` gets the translations as they come, in
    /// any order. Returns what has gone wrong, and nil when there is a translation for every block.
    func translate(
        _ blocks: [TranslationBlock], of picture: ModelPicture?, onItems: @escaping @Sendable ([TranslationItem]) async -> Void
    ) async -> ModelProblem? {
        guard !blocks.isEmpty else { return nil }
        let connection = connect()
        defer { connection.close() }
        return await withTaskGroup(of: ModelProblem?.self) { group in
            var parts = Self.parts(of: blocks).makeIterator(), problem: ModelProblem?
            func begin() {
                guard let part = parts.next() else { return }
                group.addTask { await translate(part, picture?.image, over: connection, onItems: onItems) }
            }
            for _ in 0..<Self.mostRequests { begin() }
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
    }

    /// Tells whether the service answers, which models it has, and whether the chosen one does what it is asked for.
    static func check(_ access: ModelAccess) async -> ModelCheck {
        await check(access) { ModelConnection(access) }
    }

    static func check(_ access: ModelAccess, connect: @escaping @Sendable () -> ModelConnection) async -> ModelCheck {
        let provider = access.service.provider
        guard let request = try? translationModelsRequest(provider: provider, endpoint: access.endpoint) else {
            return ModelCheck(problem: .badAddress)
        }
        let connection = connect(), body = Collected()
        defer { connection.close() }
        var problem: ModelProblem?
        do {
            try await connection.send(request) { await body.add($0) }
        } catch {
            problem = error.problem
            // Nobody has to have a list of models. The model itself will tell then.
            if [404, 405, 501].contains(error.status) { problem = nil }
        }
        if let problem { return ModelCheck(problem: problem) }
        let models = translationModels(provider: provider, body: await body.data).map { ModelChoice(id: $0.id, name: $0.name) }
        guard !access.model.isEmpty else { return ModelCheck(models: models) }
        let word = TranslationBlock(id: 1, kind: .button, text: "Good morning", maxChars: 0)
        let translator = ModelTranslator(access: access, target: "ja", glossary: Glossary(), connect: connect)
        return ModelCheck(models: models, problem: await translator.translate([word], of: nil) { _ in })
    }

    // MARK: One request

    /// Asks up to three times: again without anything special if the service does not understand the request, again after a moment
    /// if it has no time, and once more for what is missing.
    private func translate(
        _ blocks: [TranslationBlock], _ image: TranslationImage?, over connection: ModelConnection,
        onItems: @escaping @Sendable ([TranslationItem]) async -> Void
    ) async -> ModelProblem? {
        var open = blocks, isPlain = false, hasWaited = false, hasRepeated = false
        while !Task.isCancelled {
            let job = TranslationJob(target: target, blocks: open, glossary: glossary, image: isPlain ? nil : image)
            let answer = TranslationAnswer(provider: access.service.provider, blocks: open)
            var problem: ModelProblem?, isBroken = false
            do {
                try await send(job, isPlain: isPlain, over: connection) { bytes in
                    let items = answer.push(bytes: bytes)
                    if !items.isEmpty { await onItems(items) }
                    return !answer.isOver()
                }
            } catch {
                if !isPlain, [400, 413, 422].contains(error.status) {
                    isPlain = true
                    continue
                }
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

    private func send(
        _ job: TranslationJob, isPlain: Bool, over connection: ModelConnection, take: (Data) async -> Bool
    ) async throws(ModelConnection.Refusal) {
        let provider = access.service.provider, request: TranslationRequest
        do {
            request = try isPlain
                ? plainTranslationRequest(provider: provider, endpoint: access.endpoint, model: access.model, job: job)
                : translationRequest(provider: provider, endpoint: access.endpoint, model: access.model, job: job)
        } catch {
            throw ModelConnection.Refusal(problem: .badAddress)
        }
        try await connection.send(request, take: take)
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

    private actor Collected {
        private(set) var data = Data()

        /// Always wants more.
        func add(_ piece: Data) -> Bool {
            data.append(piece)
            return true
        }
    }
}

extension ModelProblem {
    /// Every other request to the same service would come to the same end.
    fileprivate var isGeneral: Bool {
        switch self {
        case .badAddress, .noKey, .badKey, .noCredit, .unknownModel, .unreachable: true
        case .tooManyRequests, .overloaded, .tooLarge, .refused, .noAnswer, .other: false
        }
    }
}
