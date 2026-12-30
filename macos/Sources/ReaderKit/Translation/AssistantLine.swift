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
        /// In seconds.
        var wait: Double?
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

    private struct Answering: Sendable {
        /// The end of the last answer has not come yet.
        var isGoingOn = false
        /// For how many seconds there may be nothing.
        var silence = 0.0
    }

    /// Says that nobody needs the rest of an answer.
    private static let stop = Data("{\"stop\":true}\n".utf8)

    /// It answers one question after the other.
    let mostRequests = 1
    private let questions: FileHandle
    private let inbox: LineInbox
    private let phase = Mutex(Phase.beginning)
    private let answering = Mutex(Answering())
    /// In seconds. So long an answer may go on by itself after its last translation, when there is another question.
    private let patience: Double
    private let onWait: @Sendable (Double) -> Void

    /// `onWait` gets to know that there may be nothing for so many seconds, before every answer and with everything that comes of it.
    init(questions: FileHandle, answers: FileHandle, patience: Double = 2, onWait: @escaping @Sendable (Double) -> Void = { _ in }) {
        self.questions = questions
        self.patience = patience
        self.onWait = onWait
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
        try await leaveLast()
        // Why nobody takes it says the next line.
        _ = await write(translationQuestion(job: job))
        answering.withLock { $0.isGoingOn = true }
        // A model may go on for minutes about something else.
        while !answer.isOver() {
            let message = try await next()
            if message.end == true { return }
            let items = message.say.map { answer.hear(text: $0) } ?? []
            guard !items.isEmpty else { continue }
            await onItems(items)
            // For whoever has got them this is a sign of life, and the next one may take as long as the first.
            onWait(answering.withLock { $0.silence })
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

    /// Reads on to the end of the last answer, whose rest nobody needs. Most of them end at once, and the others are told to.
    private func leaveLast() async throws(ModelRefusal) {
        guard answering.withLock({ $0.isGoingOn }) else { return }
        let reminder = Task { [self] in
            try await Task.sleep(for: .seconds(patience))
            // With the lock, so that it never comes behind the next question.
            answering.withLock { if $0.isGoingOn { try? questions.write(contentsOf: Self.stop) } }
        }
        defer { reminder.cancel() }
        while try await next().end != true {}
    }

    private func next() async throws(ModelRefusal) -> Message {
        while true {
            if case .over(let problem) = phase.withLock({ $0 }) { throw ModelRefusal(problem: problem) }
            guard let line = await inbox.next(), let message = try? JSONDecoder().decode(Message.self, from: line) else { throw end(.noAnswer) }
            if let trouble = message.trouble { throw end(trouble.kind.problem) }
            if message.end == true { answering.withLock { $0.isGoingOn = false } }
            guard let seconds = message.wait else { return message }
            answering.withLock { $0.silence = seconds }
            onWait(seconds)
        }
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
