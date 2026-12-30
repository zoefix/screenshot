import Export
import Foundation
import ScreenshotKit
import Synchronization

/// Writes files in the encoder service. One connection per image, so the service can end right after.
nonisolated struct EncoderClient: ImageEncoding {
    func encode(_ picture: Bitmap, job: EncodeJob) async throws -> Data {
        let description = try JSONEncoder().encode(job), connection = EncoderConnection()
        defer { connection.close() }
        return try await connection.call { $0.encode(picture.surface, job: description, reply: $1.reply) }
    }

    func convert(_ image: Data, job: EncodeJob) async throws -> Data {
        let description = try JSONEncoder().encode(job), connection = EncoderConnection()
        defer { connection.close() }
        return try await connection.call { $0.convert(image, job: description, reply: $1.reply) }
    }
}

/// A connection to the encoder service, which ends soon after the last one is gone.
nonisolated final class EncoderConnection {
    private let connection: NSXPCConnection
    private var isClosed = false

    init() {
        connection = NSXPCConnection(serviceName: AppIdentity.encoderBundleID)
        connection.remoteObjectInterface = NSXPCInterface(with: (any EncoderProtocol).self)
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.encoderBundleID))
        connection.resume()
    }

    deinit { close() }

    /// Whoever still waits for an answer gets an error, and so does everybody who asks later.
    func close() {
        guard !isClosed else { return }
        isClosed = true
        connection.invalidate()
    }

    /// Sends a request and waits for the answer. If the service dies or the connection is closed, this throws.
    nonisolated(nonsending) func call<Answer: Sendable>(
        _ request: (any EncoderProtocol, SingleAnswer<Answer>) -> Void
    ) async throws -> Answer {
        try await withCheckedThrowingContinuation { continuation in
            let answer = SingleAnswer(continuation)
            let service = connection.remoteObjectProxyWithErrorHandler { @Sendable error in
                answer.fail(.encoder(error.localizedDescription))
            } as? any EncoderProtocol
            guard let service else { return answer.fail(.encoder("no service")) }
            request(service, answer)
        }
    }
}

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
