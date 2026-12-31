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

    /// Asks the service for a sign of life. What it is given has to be called right away, whatever else the service does.
    typealias Ping = @Sendable (Service, _ beat: @escaping @Sendable () -> Void) -> Void

    private let connect: () -> NSXPCConnection
    private let ping: Ping?
    private let pulse: Double
    private let first: FirstRequest
    private var connection: NSXPCConnection
    private var isClosed = false

    /// `identifier` is that of the service; its signature is checked. `observer` is what the service may call. With a `ping` nobody waits for a
    /// service that hangs: it is ended, as if it had come to an end by itself.
    convenience init(
        _ identifier: String, _ interface: Protocol, observer: (Protocol, NSObject)? = nil, ping: Ping? = nil, onLost: (@Sendable () -> Void)? = nil
    ) {
        self.init(interface, observer: observer, ping: ping, onLost: onLost) {
            let connection = NSXPCConnection(serviceName: identifier)
            connection.setCodeSigningRequirement(PeerRequirement.text(for: identifier))
            return connection
        }
    }

    /// `pulse` is how many seconds there are from one ping to the next.
    init(
        _ interface: Protocol, observer: (Protocol, NSObject)? = nil, ping: Ping? = nil, pulse: Double = 5, onLost: (@Sendable () -> Void)? = nil,
        connect: @escaping () -> NSXPCConnection
    ) {
        let first = FirstRequest()
        self.first = first
        self.ping = ping
        self.pulse = pulse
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
    /// Swift 6.3 does not always find the way back to it out of a function that is `nonisolated(nonsending)`. A service that takes longer than
    /// `limit`, in seconds, hangs as well.
    func call<Answer: Sendable>(
        isolation: isolated (any Actor)? = #isolation, within limit: Double? = nil, _ request: (Service, SingleAnswer<Answer>) -> Void
    ) async throws -> Answer {
        guard first.begin() else { return try await send(isolation: isolation, within: limit, request) }
        defer { first.end() }
        var losses = 0, hangs = 0
        while true {
            do {
                return try await send(isolation: isolation, within: limit, request)
            } catch ExportError.serviceLost where !isClosed && losses < 1 {
                // It has probably come at the very moment when the service was about to end after its last job. The system starts a new one.
                losses += 1
            } catch ExportError.serviceHangs where !isClosed && hangs < (limit == nil ? 3 : 1) {
                // Whatever the system was waiting for takes up to half a minute.
                hangs += 1
            }
            connection.invalidate()
            connection = connect()
        }
    }

    private func send<Answer: Sendable>(
        isolation: isolated (any Actor)?, within limit: Double?, _ request: (Service, SingleAnswer<Answer>) -> Void
    ) async throws -> Answer {
        var pulse: ServicePulse?
        defer { pulse?.stop() }
        return try await withCheckedThrowingContinuation { continuation in
            let answer = SingleAnswer(continuation)
            let service = connection.remoteObjectProxyWithErrorHandler { @Sendable error in
                let error = error as NSError, isLost = [NSXPCConnectionInterrupted, NSXPCConnectionInvalid].contains(error.code)
                answer.fail(isLost && error.domain == NSCocoaErrorDomain ? .serviceLost : .encoder(error.localizedDescription))
            } as? Service
            guard let service else { return answer.fail(.encoder("no service")) }
            request(service, answer)
            // What becomes of these questions must not decide about the request.
            guard let ping, let quiet = connection.remoteObjectProxy as? Service else { return }
            nonisolated(unsafe) let (peer, connection) = (quiet, connection)
            pulse = ServicePulse(every: self.pulse, limit: limit) { ping(peer, $0) } onSilence: {
                Log.output.error("A service hangs, and is ended: \(connection.serviceName ?? "?", privacy: .public) \(connection.processIdentifier)")
                // It would not even notice that nobody is connected any more.
                if connection.processIdentifier > 0, connection.processIdentifier != getpid() { kill(connection.processIdentifier, SIGKILL) }
                answer.fail(.serviceHangs)
            }
        }
    }
}
