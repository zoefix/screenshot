import Export
import Foundation
import Synchronization

/// Passes on the first answer. XPC may report an error after a reply, and a continuation accepts only one of them.
nonisolated final class SingleAnswer<Answer: Sendable>: Sendable {
    private let continuation: Mutex<CheckedContinuation<Answer, any Error>?>

    init(_ continuation: CheckedContinuation<Answer, any Error>) { self.continuation = Mutex(continuation) }

    func succeed(_ answer: Answer) { take()?.resume(returning: answer) }
    func fail(_ error: ExportError) { take()?.resume(throwing: error) }

    private func take() -> CheckedContinuation<Answer, any Error>? {
        continuation.withLock { value in
            defer { value = nil }
            return value
        }
    }
}

nonisolated extension SingleAnswer where Answer == Data {
    /// For requests that are answered with data or with the reason there is none.
    var reply: @Sendable (Data?, String?) -> Void {
        { data, reason in
            if let data { self.succeed(data) } else { self.fail(.encoder(reason ?? "no data")) }
        }
    }
}
