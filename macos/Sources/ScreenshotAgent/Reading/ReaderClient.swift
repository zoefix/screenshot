import Foundation
import ScreenshotKit
import Synchronization

/// Why there is no result. Says nothing about what was in the image.
nonisolated enum ReadingError: Error, Equatable {
    /// The service is gone, or it has refused.
    case service(String)
}

/// Finds text and codes in the reader service. Every request has a connection of its own, and the service stops its
/// work as soon as that ends.
nonisolated struct ReaderClient: Sendable {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult {
        let description = try JSONEncoder().encode(job)
        let data = try await ask { (service: any ReaderProtocol, answer: FirstAnswer<Data>) in
            service.read(bitmap.surface, job: description) { data, reason in
                if let data { answer.succeed(data) } else { answer.fail(ReadingError.service(reason ?? "no result")) }
            }
        }
        // The error of the decoder would quote the text.
        guard let result = try? JSONDecoder().decode(ReadResult.self, from: data) else {
            throw ReadingError.service("unknown result")
        }
        return result
    }

    /// Returns when the system has its models ready, which takes up to a minute after an installation, or when there is
    /// nothing more to wait for.
    func prepare() async {
        try? await ask { (service: any ReaderProtocol, answer: FirstAnswer<Void>) in
            service.prepare { answer.succeed(()) }
        }
    }

    /// Sends a request and waits for the answer. Throws when the service dies, and at once when the task is cancelled.
    private func ask<Answer: Sendable>(
        _ request: (any ReaderProtocol, FirstAnswer<Answer>) -> Void
    ) async throws -> Answer {
        let connection = NSXPCConnection(serviceName: AppIdentity.readerBundleID)
        connection.remoteObjectInterface = NSXPCInterface(with: (any ReaderProtocol).self)
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.readerBundleID))
        connection.resume()
        defer { connection.invalidate() }

        let answer = FirstAnswer<Answer>()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (waiting: CheckedContinuation<Answer, any Error>) in
                guard answer.isExpected(by: waiting) else { return }
                let service = connection.remoteObjectProxyWithErrorHandler { @Sendable error in
                    answer.fail(ReadingError.service(error.localizedDescription))
                } as? any ReaderProtocol
                guard let service else { return answer.fail(ReadingError.service("no service")) }
                request(service, answer)
            }
        } onCancel: {
            answer.fail(CancellationError())
        }
    }
}

/// Whatever comes first: the reply, the end of the service, or that nobody waits anymore. Nothing after it counts.
private nonisolated final class FirstAnswer<Answer: Sendable>: Sendable {
    private nonisolated enum State: Sendable {
        case open
        case expected(CheckedContinuation<Answer, any Error>)
        /// Before anybody was waiting for it.
        case early(Result<Answer, any Error>)
        case given
    }

    private let state = Mutex(State.open)

    func succeed(_ answer: Answer) { give(.success(answer)) }
    func fail(_ error: any Error) { give(.failure(error)) }

    /// Whether the answer is still to come. If not, the one who waits gets it now.
    func isExpected(by waiting: CheckedContinuation<Answer, any Error>) -> Bool {
        let answer = state.withLock { state -> Result<Answer, any Error>? in
            guard case .early(let answer) = state else {
                state = .expected(waiting)
                return nil
            }
            state = .given
            return answer
        }
        if let answer { waiting.resume(with: answer) }
        return answer == nil
    }

    private func give(_ answer: Result<Answer, any Error>) {
        let waiting = state.withLock { state -> CheckedContinuation<Answer, any Error>? in
            switch state {
            case .open:
                state = .early(answer)
                return nil
            case .expected(let waiting):
                state = .given
                return waiting
            case .early, .given:
                return nil
            }
        }
        waiting?.resume(with: answer)
    }
}
