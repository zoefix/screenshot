import Foundation
import ScreenshotCore
import ScreenshotKit

/// The way to a model: a service on the network, or an assistant on this Mac.
protocol ModelLine: Sendable {
    /// So many requests go on at the same time.
    var mostRequests: Int { get }

    /// Reads what comes back.
    func answer(to blocks: [TranslationBlock]) -> TranslationAnswer

    /// Sends a request, and hands on the translations as they come. `without` is what the model does not accept. Returns when
    /// nothing more is needed or nothing more comes.
    func ask(
        _ job: TranslationJob, without: Set<ModelWish>, _ answer: TranslationAnswer, onItems: @Sendable ([TranslationItem]) async -> Void
    ) async throws(ModelRefusal)

    /// Nothing more is asked this time.
    func close()
}

/// Why there is no answer that could be read.
struct ModelRefusal: Error {
    /// Of HTTP. 0 when there was no answer at all.
    var status = 0
    var problem: ModelProblem
    /// What there was in the request that not every model accepts.
    var wishes: [ModelWish] = []
    /// What the service did not like about the request, if it says so.
    var complaint: ModelWish?
    /// Somebody was there, but the connection broke. That happens when one was kept open for too long, and hardly ever twice.
    var isBroken = false

    /// The request was wrong for this model, and not the key, the account or the texts.
    var isAboutTheRequest: Bool {
        guard [400, 413, 422].contains(status) else { return false }
        return switch problem {
        case .other, .tooLarge: true
        default: false
        }
    }
}

/// A service, in the format that it understands.
struct ServiceLine: ModelLine {
    /// A model on this Mac answers one after the other, and those that wait for their turn would give up.
    var mostRequests: Int { access.isOnThisMac ? 1 : 3 }
    private let access: ModelAccess
    private let connection: ModelConnection

    /// `access` may only differ from that of the connection in what the model is asked for.
    init(_ connection: ModelConnection, _ access: ModelAccess? = nil) {
        self.access = access ?? connection.access
        self.connection = connection
    }

    func answer(to blocks: [TranslationBlock]) -> TranslationAnswer { TranslationAnswer(protocol: access.protocol.core, blocks: blocks) }

    func ask(
        _ job: TranslationJob, without: Set<ModelWish>, _ answer: TranslationAnswer, onItems: @Sendable ([TranslationItem]) async -> Void
    ) async throws(ModelRefusal) {
        var access = access
        access.model.traits.without = Array(without)
        guard let request = try? translationRequest(way: access.way, job: job, wishes: access.wishes) else { throw ModelRefusal(problem: .badAddress) }
        try await connection.send(request) { bytes in
            let items = answer.push(bytes: bytes)
            if !items.isEmpty { await onItems(items) }
            return !answer.isOver()
        }
    }

    func close() { connection.close() }
}
