import Export
import Foundation
import ScreenshotKit
import Synchronization

/// A connection to one of the app's own services. The service ends soon after the last one is gone.
nonisolated final class ServiceConnection<Service> {
    /// Whether the first request is on its way. Until it is answered nobody knows whether the service has noticed this connection.
    private final class FirstRequest: Sendable {
        private enum State { case none, pending, over }

        private let state = Mutex(State.none)

        var isPending: Bool { state.withLock { $0 == .pending } }

        /// Whether this is the one.
        func begin() -> Bool {
            state.withLock { state in
                guard state == .none else { return false }
                state = .pending
                return true
            }
        }

        func end() { state.withLock { $0 = .over } }
    }

    private let connect: () -> NSXPCConnection
    private let first: FirstRequest
    private var connection: NSXPCConnection
    private var isClosed = false

    /// `identifier` is that of the service; its signature is checked. `observer` is what the service may call.
    convenience init(_ identifier: String, _ interface: Protocol, observer: (Protocol, NSObject)? = nil, onLost: (@Sendable () -> Void)? = nil) {
        self.init(interface, observer: observer, onLost: onLost) {
            let connection = NSXPCConnection(serviceName: identifier)
            connection.setCodeSigningRequirement(PeerRequirement.text(for: identifier))
            return connection
        }
    }

    init(_ interface: Protocol, observer: (Protocol, NSObject)? = nil, onLost: (@Sendable () -> Void)? = nil, connect: @escaping () -> NSXPCConnection) {
        let first = FirstRequest()
        self.first = first
        self.connect = {
            let connection = connect()
            connection.remoteObjectInterface = NSXPCInterface(with: interface)
            if let observer {
                connection.exportedInterface = NSXPCInterface(with: observer.0)
                connection.exportedObject = observer.1
            }
            // Whoever waits for the first answer learns about it there.
            connection.interruptionHandler = { if !first.isPending { onLost?() } }
            connection.resume()
            return connection
        }
        connection = self.connect()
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

    /// Sends a request and waits for the answer. If the service dies or the connection is closed, this throws. `isolation` is that of whoever asks:
    /// Swift 6.3 does not always find the way back to it out of a function that is `nonisolated(nonsending)`.
    func call<Answer: Sendable>(
        isolation: isolated (any Actor)? = #isolation, _ request: (Service, SingleAnswer<Answer>) -> Void
    ) async throws -> Answer {
        guard first.begin() else { return try await send(isolation: isolation, request) }
        defer { first.end() }
        do {
            return try await send(isolation: isolation, request)
        } catch ExportError.serviceLost where !isClosed {
            // It has probably come at the very moment when the service was about to end after its last job. The system starts a new one.
            connection.invalidate()
            connection = connect()
            return try await send(isolation: isolation, request)
        }
    }

    private func send<Answer: Sendable>(
        isolation: isolated (any Actor)?, _ request: (Service, SingleAnswer<Answer>) -> Void
    ) async throws -> Answer {
        try await withCheckedThrowingContinuation { continuation in
            let answer = SingleAnswer(continuation)
            let service = connection.remoteObjectProxyWithErrorHandler { @Sendable error in
                let error = error as NSError, isLost = [NSXPCConnectionInterrupted, NSXPCConnectionInvalid].contains(error.code)
                answer.fail(isLost && error.domain == NSCocoaErrorDomain ? .serviceLost : .encoder(error.localizedDescription))
            } as? Service
            guard let service else { return answer.fail(.encoder("no service")) }
            request(service, answer)
        }
    }
}
