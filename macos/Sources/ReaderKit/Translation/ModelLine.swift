import Foundation
import ScreenshotCore
import ScreenshotKit

/// The way to a model: a service on the network, or an assistant on this Mac.
protocol ModelLine: Sendable {
    /// So many requests go on at the same time.
    var mostRequests: Int { get }

    /// Reads what comes back.
    func answer(to blocks: [TranslationBlock]) -> TranslationAnswer

    /// Sends a request, and hands on the translations as they come. `isPlain` leaves out everything that not every model
    /// understands. Returns when nothing more is needed or nothing more comes.
    func ask(
        _ job: TranslationJob, isPlain: Bool, _ answer: TranslationAnswer, onItems: @Sendable ([TranslationItem]) async -> Void
    ) async throws(ModelRefusal)

    /// Nothing more is asked this time.
    func close()
}

/// Why there is no answer that could be read.
struct ModelRefusal: Error {
    /// Of HTTP. 0 when there was no answer at all.
    var status = 0
    var problem: ModelProblem
    /// Somebody was there, but the connection broke. That happens when one was kept open for too long, and hardly ever twice.
    var isBroken = false
}

/// A service, in the format that it understands.
struct ServiceLine: ModelLine {
    let mostRequests = 3
    private let access: ModelAccess
    private let connection: ModelConnection

    init(_ connection: ModelConnection) {
        access = connection.access
        self.connection = connection
    }

    func answer(to blocks: [TranslationBlock]) -> TranslationAnswer { TranslationAnswer(provider: access.service.provider, blocks: blocks) }

    func ask(
        _ job: TranslationJob, isPlain: Bool, _ answer: TranslationAnswer, onItems: @Sendable ([TranslationItem]) async -> Void
    ) async throws(ModelRefusal) {
        let provider = access.service.provider, request: TranslationRequest
        do {
            request = try isPlain
                ? plainTranslationRequest(provider: provider, endpoint: access.endpoint, model: access.model, job: job)
                : translationRequest(provider: provider, endpoint: access.endpoint, model: access.model, job: job)
        } catch {
            throw ModelRefusal(problem: .badAddress)
        }
        try await connection.send(request) { bytes in
            let items = answer.push(bytes: bytes)
            if !items.isEmpty { await onItems(items) }
            return !answer.isOver()
        }
    }

    func close() { connection.close() }
}
