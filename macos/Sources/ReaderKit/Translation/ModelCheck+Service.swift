import Foundation
import ScreenshotCore
import ScreenshotKit

extension ModelCheck {
    /// Pages of a list. Even the longest one has only a few.
    private static let mostPages = 50

    /// Without a model: whether the service accepts the key, and which models it has. With one: whether that does what it is asked
    /// for, and what of it.
    static func of(_ access: ModelAccess, onWait: @escaping @Sendable (Double) -> Void = { _ in }) async -> ModelCheck {
        await of(access) { ModelConnection(access, onWait: onWait) }
    }

    static func of(_ access: ModelAccess, connect: @escaping @Sendable () -> ModelConnection) async -> ModelCheck {
        guard let inquiry = try? translationInquiry(way: access.way) else { return ModelCheck(problem: .badAddress) }
        let connection = connect()
        defer { connection.close() }
        return access.model.isNone ? await list(access, inquiry, over: connection) : await attempt(access, inquiry, over: connection, connect)
    }

    // MARK: Models

    private static func list(_ access: ModelAccess, _ inquiry: TranslationInquiry, over connection: ModelConnection) async -> ModelCheck {
        do {
            if let key = inquiry.key { _ = try await connection.fetch(key) }
        } catch {
            return ModelCheck(problem: error.problem)
        }
        var problem: ModelProblem?
        for first in inquiry.lists {
            do {
                let models = try await models(access, from: first, over: connection)
                if !models.isEmpty { return ModelCheck(models: models) }
            } catch {
                switch error.problem {
                case .badKey, .noKey, .noCredit, .unreachable: return ModelCheck(problem: error.problem)
                // Nobody has to have a list of models. The model itself will tell then.
                default: if ![404, 405, 501].contains(error.status) { problem = problem ?? error.problem }
                }
            }
        }
        return ModelCheck(problem: problem)
    }

    private static func models(
        _ access: ModelAccess, from first: TranslationRequest, over connection: ModelConnection
    ) async throws(ModelRefusal) -> [ModelChoice] {
        var models: [ModelChoice] = [], known: Set<String> = [], next: TranslationRequest? = first
        for _ in 0..<mostPages {
            guard let request = next else { break }
            let page = translationModels(way: access.way, asked: request.url, body: try await connection.fetch(request))
            if let failure = page.failure { throw ModelRefusal(problem: ModelProblem(failure)) }
            models += page.models.filter { known.insert($0.id).inserted }.map(ModelChoice.init)
            next = page.next
        }
        return models
    }

    // MARK: The chosen model

    private static func attempt(
        _ access: ModelAccess, _ inquiry: TranslationInquiry, over connection: ModelConnection, _ connect: @escaping @Sendable () -> ModelConnection
    ) async -> ModelCheck {
        var access = access
        // What it has refused before may work by now.
        access.model.traits.without = []
        if let request = inquiry.model, let told = try? await connection.fetch(request) {
            access.model.traits = ModelTraits(translationTraits(way: access.way, body: told))
        }
        let start = ContinuousClock.now, outcome = await translate(access, connect)
        let seconds = (ContinuousClock.now - start) / .seconds(1)
        guard outcome.problem == nil else { return ModelCheck(problem: outcome.problem) }
        var traits = access.model.traits
        traits.refuse(outcome.refused)
        traits.refuse(await culprits(among: outcome.suspected, besides: outcome.refused, access, connect))
        return ModelCheck(traits: traits, seconds: seconds)
    }

    /// Which of these it was, when the service did not say so.
    private static func culprits(
        among suspected: Set<ModelWish>, besides refused: Set<ModelWish>, _ access: ModelAccess, _ connect: @escaping @Sendable () -> ModelConnection
    ) async -> Set<ModelWish> {
        guard !suspected.isEmpty else { return [] }
        func isAccepted(_ wishes: Set<ModelWish>) async -> Bool {
            var access = access
            access.model.traits.without = ModelWish.allCases.filter { !wishes.contains($0) }
            let outcome = await translate(access, connect)
            return outcome.problem == nil && outcome.refused.isEmpty && outcome.suspected.isEmpty
        }
        var culprits: Set<ModelWish> = []
        for wish in ModelWish.allCases where suspected.contains(wish) {
            if await !isAccepted([wish]) { culprits.insert(wish) }
        }
        // Each of them is fine by itself, so two of them do not get along. The user has asked for all but the form.
        guard culprits.isEmpty else { return culprits }
        for wish in [ModelWish.form] + ModelWish.allCases.filter({ $0 != .form }) where suspected.contains(wish) {
            if await isAccepted(suspected.subtracting([wish])) { return [wish] }
        }
        return suspected
    }

    /// A word with everything that the user wants.
    private static func translate(_ access: ModelAccess, _ connect: @escaping @Sendable () -> ModelConnection) async -> ModelTranslator.Outcome {
        let word = TranslationBlock(id: 1, kind: .button, text: "Good morning", maxChars: 0)
        let picture = access.options.sendsPicture && access.model.traits.maySee ? ModelPicture.blank : nil
        let translator = ModelTranslator(target: "ja", glossary: Glossary(), without: Set(access.model.traits.without)) {
            // The options may have changed since the first connection.
            ServiceLine(connect(), access)
        }
        return await translator.translate([word], of: picture) { _ in }
    }
}
