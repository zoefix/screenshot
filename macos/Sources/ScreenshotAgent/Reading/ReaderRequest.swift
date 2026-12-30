import Foundation
import IOSurface
import ScreenshotKit
import Synchronization

/// One request to the reader service. Each has a connection of its own, and the service stops its work as soon as that ends.
nonisolated enum ReaderRequest {
    /// Sends a request and waits for the answer. Throws when the service dies, and at once when the task is cancelled. `observer` is
    /// what the service may call until then.
    static func send<Answer: Sendable>(
        observer: (any TranslateObserver & Sendable)? = nil, connect: () -> NSXPCConnection = ReaderRequest.connection,
        _ request: (any ReaderProtocol, FirstAnswer<Answer>) -> Void
    ) async throws -> Answer {
        let listener = observer.map { Listener($0) }
        do {
            return try await send(over: connect(), listener, request)
        } catch ReadingError.lost where listener?.hasHeard != true {
            // It has probably come at the very moment when the service was about to end after its last job. The system starts a new one.
            return try await send(over: connect(), listener, request)
        }
    }

    /// To the reader service of the app, and to nobody who only has its name.
    static func connection() -> NSXPCConnection {
        let connection = NSXPCConnection(serviceName: AppIdentity.readerBundleID)
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.readerBundleID))
        return connection
    }

    /// Hands on what the service tells, and knows whether it has told anything.
    private nonisolated final class Listener: NSObject, TranslateObserver, Sendable {
        private let observer: any TranslateObserver & Sendable
        private let isTold = Mutex(false)

        init(_ observer: any TranslateObserver & Sendable) { self.observer = observer }

        var hasHeard: Bool { isTold.withLock { $0 } }

        func found(page: Data) { hear { $0.found(page: page) } }
        func lettered(_ atlas: IOSurface, blocks: Data) { hear { $0.lettered(atlas, blocks: blocks) } }
        func refining() { hear { $0.refining() } }

        private func hear(_ tell: (any TranslateObserver) -> Void) {
            isTold.withLock { $0 = true }
            tell(observer)
        }
    }

    private static func send<Answer: Sendable>(
        over connection: NSXPCConnection, _ listener: Listener?, _ request: (any ReaderProtocol, FirstAnswer<Answer>) -> Void
    ) async throws -> Answer {
        connection.remoteObjectInterface = NSXPCInterface(with: (any ReaderProtocol).self)
        if let listener {
            connection.exportedInterface = NSXPCInterface(with: (any TranslateObserver).self)
            connection.exportedObject = listener
        }
        connection.resume()
        defer { connection.invalidate() }

        let answer = FirstAnswer<Answer>()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (waiting: CheckedContinuation<Answer, any Error>) in
                guard answer.isExpected(by: waiting) else { return }
                let service = connection.remoteObjectProxyWithErrorHandler { @Sendable error in
                    let error = error as NSError, isLost = [NSXPCConnectionInterrupted, NSXPCConnectionInvalid].contains(error.code)
                    let reason = isLost && error.domain == NSCocoaErrorDomain ? ReadingError.lost : ReadingError.service(error.localizedDescription)
                    answer.fail(reason)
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
nonisolated final class FirstAnswer<Answer: Sendable>: Sendable {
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
    fileprivate func isExpected(by waiting: CheckedContinuation<Answer, any Error>) -> Bool {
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

nonisolated extension FirstAnswer where Answer == Data {
    /// For requests that are answered with data or with the reason there is none.
    var reply: @Sendable (Data?, String?) -> Void {
        { data, reason in
            if let data { self.succeed(data) } else { self.fail(ReadingError.service(reason ?? "no result")) }
        }
    }
}
