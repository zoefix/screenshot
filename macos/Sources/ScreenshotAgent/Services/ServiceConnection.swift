import Export
import Foundation
import ScreenshotKit

/// A connection to one of the app's own services. The service ends soon after the last one is gone.
nonisolated final class ServiceConnection<Service> {
    private let connection: NSXPCConnection
    private var isClosed = false

    /// `identifier` is that of the service; its signature is checked. `observer` is what the service may call.
    init(_ identifier: String, _ interface: Protocol, observer: (Protocol, NSObject)? = nil, onLost: (@Sendable () -> Void)? = nil) {
        connection = NSXPCConnection(serviceName: identifier)
        connection.remoteObjectInterface = NSXPCInterface(with: interface)
        if let observer {
            connection.exportedInterface = NSXPCInterface(with: observer.0)
            connection.exportedObject = observer.1
        }
        connection.interruptionHandler = onLost
        connection.setCodeSigningRequirement(PeerRequirement.text(for: identifier))
        connection.resume()
    }

    deinit { close() }

    /// Of the service. 0 before the first answer.
    var process: pid_t { connection.processIdentifier }

    /// Whoever still waits for an answer gets an error, and so does everybody who asks later.
    func close() {
        guard !isClosed else { return }
        isClosed = true
        connection.interruptionHandler = nil
        connection.invalidate()
    }

    /// Sends a request and waits for the answer. If the service dies or the connection is closed, this throws.
    nonisolated(nonsending) func call<Answer: Sendable>(_ request: (Service, SingleAnswer<Answer>) -> Void) async throws -> Answer {
        try await withCheckedThrowingContinuation { continuation in
            let answer = SingleAnswer(continuation)
            let service = connection.remoteObjectProxyWithErrorHandler { @Sendable error in
                answer.fail(.encoder(error.localizedDescription))
            } as? Service
            guard let service else { return answer.fail(.encoder("no service")) }
            request(service, answer)
        }
    }
}
