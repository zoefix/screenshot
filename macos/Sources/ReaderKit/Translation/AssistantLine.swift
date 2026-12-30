import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization

/// Asks an assistant through the program that the app has started for it, in lines of JSON. What they mean is written down in
/// `core/screenshot-assistants/src/speech.rs`. The program ends when it is hung up.
final class AssistantLine: ModelLine {
    private struct Message: Decodable {
        struct Ready: Decodable { var sees: Bool }
        struct Trouble: Decodable { var kind: AssistantTrouble }

        var ready: Ready?
        var say: String?
        var end: Bool?
        var trouble: Trouble?
    }

    private enum Phase: Sendable {
        case beginning
        case ready(sees: Bool)
        /// Nothing comes after this, whatever it is asked.
        case over(ModelProblem)
    }

    /// It answers one question after the other.
    let mostRequests = 1
    private let questions: FileHandle
    private let inbox: LineInbox
    private let phase = Mutex(Phase.beginning)

    init(questions: FileHandle, answers: FileHandle) {
        self.questions = questions
        inbox = LineInbox(answers)
        // The program may be gone by the time somebody asks, and that must not end this process.
        _ = fcntl(questions.fileDescriptor, F_SETNOSIGPIPE, 1)
    }

    func answer(to blocks: [TranslationBlock]) -> TranslationAnswer { TranslationAnswer(protocol: .chat, blocks: blocks) }

    func ask(
        _ job: TranslationJob, without: Set<ModelWish>, _ answer: TranslationAnswer, onItems: @Sendable ([TranslationItem]) async -> Void
    ) async throws(ModelRefusal) {
        var job = job
        // Getting ready takes longer than anything else, so whatever stands in the way is known before anything is sent.
        if try await !sees() || without.contains(.image) { job.image = nil }
        // Why nobody takes it says the next line.
        _ = await write(translationQuestion(job: job))
        while true {
            let message = try await next()
            if message.end == true { return }
            let items = message.say.map { answer.hear(text: $0) } ?? []
            if !items.isEmpty { await onItems(items) }
        }
    }

    /// There may be another question, so this keeps the line.
    func close() {}

    /// Whoever is at the other end stops at once, and goes.
    func hangUp() {
        inbox.end()
        try? questions.close()
    }

    /// Whether it can be shown a picture.
    private func sees() async throws(ModelRefusal) -> Bool {
        if case .ready(let sees) = phase.withLock({ $0 }) { return sees }
        guard let ready = try await next().ready else { throw end(.noAnswer) }
        phase.withLock { $0 = .ready(sees: ready.sees) }
        return ready.sees
    }

    private func next() async throws(ModelRefusal) -> Message {
        if case .over(let problem) = phase.withLock({ $0 }) { throw ModelRefusal(problem: problem) }
        guard let line = await inbox.next(), let message = try? JSONDecoder().decode(Message.self, from: line) else { throw end(.noAnswer) }
        if let trouble = message.trouble { throw end(trouble.kind.problem) }
        return message
    }

    private func end(_ problem: ModelProblem) -> ModelRefusal {
        phase.withLock { $0 = .over(problem) }
        return ModelRefusal(problem: problem)
    }

    /// A question with a picture is larger than what a pipe holds, so this waits until it is taken. Not on a thread that tasks share.
    private func write(_ line: Data) async -> Bool {
        await withCheckedContinuation { done in
            DispatchQueue.global(qos: .userInitiated).async { [questions] in done.resume(returning: (try? questions.write(contentsOf: line)) != nil) }
        }
    }
}
