import CoreGraphics
import Foundation
import IOSurface
import ScreenshotKit

/// Translates pictures in the reader service, which gets them without a copy and gives back nothing but the parts that change.
nonisolated struct TranslatorClient: Translating {
    var room = AssistantRoom.shared

    func translate(
        _ picture: Bitmap, job: TranslateJob, onEvent: @escaping @Sendable (TranslationEvent) -> Void
    ) async throws -> TranslationOutcome {
        let description = try JSONEncoder().encode(job), observer = Observer(colorSpace: picture.colorSpace, onEvent: onEvent)
        let assistant = job.assistant.flatMap { choice in
            do { return try room.take(choice) } catch {
                Log.app.error("The assistants cannot be asked: \((error as NSError).domain, privacy: .public) \((error as NSError).code)")
                return nil
            }
        }
        // When the job is done, or nobody needs it any more, the assistant goes as well.
        defer { assistant?.close() }
        let data: Data = try await ReaderRequest.send(observer: observer) {
            $0.translate(picture.surface, job: description, questions: assistant?.questions, answers: assistant?.answers, reply: $1.reply)
        }
        return try Self.decoded(TranslationOutcome.self, from: data)
    }

    func letter(_ picture: Bitmap, job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock]) {
        let description = try JSONEncoder().encode(job)
        let answer = try await ReaderRequest.send { (service: any ReaderProtocol, answer: FirstAnswer<Lettering>) in
            service.letter(picture.surface, job: description) { atlas, blocks, reason in
                if let atlas, let blocks {
                    answer.succeed(Lettering(atlas: atlas, blocks: blocks))
                } else {
                    answer.fail(ReadingError.service(reason ?? "no result"))
                }
            }
        }
        return (Bitmap(surface: answer.atlas, colorSpace: picture.colorSpace), try Self.decoded([LetteredBlock].self, from: answer.blocks))
    }

    private nonisolated struct Lettering: Sendable {
        let atlas: IOSurface
        let blocks: Data
    }

    /// The error of the decoder would quote the texts.
    private static func decoded<Answer: Decodable>(_ type: Answer.Type, from data: Data) throws -> Answer {
        guard let answer = try? JSONDecoder().decode(type, from: data) else { throw ReadingError.service("unknown result") }
        return answer
    }

    /// What the service calls, on a thread of the connection and always before the answer.
    private nonisolated final class Observer: NSObject, TranslateObserver, Sendable {
        /// The atlas has the colors of the picture that it belongs to.
        private let colorSpace: CGColorSpace
        private let onEvent: @Sendable (TranslationEvent) -> Void

        init(colorSpace: CGColorSpace, onEvent: @escaping @Sendable (TranslationEvent) -> Void) {
            self.colorSpace = colorSpace
            self.onEvent = onEvent
        }

        func found(page: Data) {
            if let page = try? JSONDecoder().decode(TranslationPage.self, from: page) { onEvent(.page(page)) }
        }

        func lettered(_ atlas: IOSurface, blocks: Data) {
            guard let blocks = try? JSONDecoder().decode([LetteredBlock].self, from: blocks) else { return }
            onEvent(.lettered(Bitmap(surface: atlas, colorSpace: colorSpace), blocks))
        }

        func refining() { onEvent(.refining) }
    }
}
