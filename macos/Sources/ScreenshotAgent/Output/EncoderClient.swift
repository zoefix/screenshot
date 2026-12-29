import Foundation
import ScreenshotKit
import Synchronization

/// Talks to the encoder service. One connection per image, so the service can end right after.
nonisolated struct EncoderClient: ImageEncoding {
    func encode(_ picture: Picture, job: EncodeJob) async throws -> Data {
        let description = try JSONEncoder().encode(job)
        return try await call { $0.encode(picture.surface, job: description, reply: $1) }
    }

    func convert(_ image: Data, job: EncodeJob) async throws -> Data {
        let description = try JSONEncoder().encode(job)
        return try await call { $0.convert(image, job: description, reply: $1) }
    }

    private func call(_ request: @escaping (any EncoderProtocol, @escaping @Sendable (Data?, String?) -> Void) -> Void) async throws -> Data {
        let connection = NSXPCConnection(serviceName: AppIdentity.encoderBundleID)
        connection.remoteObjectInterface = NSXPCInterface(with: (any EncoderProtocol).self)
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.encoderBundleID))
        connection.resume()
        defer { connection.invalidate() }

        return try await withCheckedThrowingContinuation { continuation in
            let answer = SingleAnswer(continuation)
            let service = connection.remoteObjectProxyWithErrorHandler { answer.fail($0.localizedDescription) } as? any EncoderProtocol
            guard let service else { return answer.fail("no service") }
            request(service) { data, reason in
                if let data { answer.succeed(data) } else { answer.fail(reason ?? "no data") }
            }
        }
    }
}

/// XPC may report an error after a reply, a continuation accepts only the first.
private nonisolated final class SingleAnswer: Sendable {
    private let continuation: Mutex<CheckedContinuation<Data, any Error>?>

    init(_ continuation: CheckedContinuation<Data, any Error>) { self.continuation = Mutex(continuation) }

    func succeed(_ data: Data) { take()?.resume(returning: data) }
    func fail(_ reason: String) { take()?.resume(throwing: ExportError.encoder(reason)) }

    private func take() -> CheckedContinuation<Data, any Error>? {
        continuation.withLock { value in
            defer { value = nil }
            return value
        }
    }
}
