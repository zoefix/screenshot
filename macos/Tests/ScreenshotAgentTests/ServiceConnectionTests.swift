import Export
import Foundation
import Synchronization
import Testing
@testable import ScreenshotAgent

@objc private nonisolated protocol Echo {
    func echo(_ text: String, reply: @escaping @Sendable (String) -> Void)
    func ping(reply: @escaping @Sendable () -> Void)
}

/// A service in this process. It cuts off the first connections instead of answering, as if it had ended at that moment.
private nonisolated final class EchoService: NSObject, NSXPCListenerDelegate, Sendable {
    private nonisolated final class Answering: NSObject, Echo {
        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) { reply(text) }
        func ping(reply: @escaping @Sendable () -> Void) { reply() }
    }

    private nonisolated final class Ending: NSObject, Echo {
        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) { NSXPCConnection.current()?.invalidate() }
        func ping(reply: @escaping @Sendable () -> Void) {}
    }

    /// Never answers, and may tell that it is there anyway. The connection forgets about replies that are gone, so it keeps them.
    private nonisolated final class Hanging: NSObject, Echo, Sendable {
        private let isAlive: Bool
        private let replies = Mutex<[@Sendable (String) -> Void]>([]), pings = Mutex<[@Sendable () -> Void]>([])

        init(isAlive: Bool) { self.isAlive = isAlive }

        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) {
            replies.withLock { $0.append(reply) }
            guard isAlive else { return }
            // It only takes its time.
            DispatchQueue.global().asyncAfter(deadline: .now() + 1) { [self] in replies.withLock { $0.removeLast() }(text) }
        }

        func ping(reply: @escaping @Sendable () -> Void) { if isAlive { reply() } else { pings.withLock { $0.append(reply) } } }
    }

    private let deaths: Int, hangs: Int, isSlow: Bool
    private let visits = Mutex(0)

    init(deaths: Int, hangs: Int = 0, isSlow: Bool = false) { (self.deaths, self.hangs, self.isSlow) = (deaths, hangs, isSlow) }

    var visitors: Int { visits.withLock { $0 } }

    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        let number = visits.withLock { visits in
            visits += 1
            return visits
        }
        connection.exportedInterface = NSXPCInterface(with: (any Echo).self)
        connection.exportedObject = number <= deaths ? Ending() : isSlow || number <= hangs ? Hanging(isAlive: isSlow) : Answering()
        connection.resume()
        return true
    }
}

@Suite(.timeLimit(.minutes(1))) struct ServiceConnectionTests {
    private func ask(
        _ words: [String], deaths: Int = 0, hangs: Int = 0, isSlow: Bool = false
    ) async -> (answers: [String?], visitors: Int, losses: Int) {
        let service = EchoService(deaths: deaths, hangs: hangs, isSlow: isSlow), listener = NSXPCListener.anonymous(), losses = Mutex(0)
        listener.delegate = service
        listener.resume()
        defer { listener.invalidate() }
        let endpoint = listener.endpoint
        let connection = ServiceConnection<any Echo>(
            (any Echo).self, ping: { $0.ping(reply: $1) }, pulse: 0.1, onLost: { losses.withLock { $0 += 1 } }
        ) {
            NSXPCConnection(listenerEndpoint: endpoint)
        }
        defer { connection.close() }
        var answers: [String?] = []
        for word in words {
            answers.append(try? await connection.call { (echo: any Echo, answer: SingleAnswer<String>) in echo.echo(word) { answer.succeed($0) } })
        }
        return (answers, service.visitors, losses.withLock { $0 })
    }

    @Test func aServiceThatHasJustEndedIsAskedOnceMore() async {
        let (answers, visitors, losses) = await ask(["one", "two"], deaths: 1)
        #expect(answers == ["one", "two"] && visitors == 2 && losses == 0)
    }

    @Test func oneThatAlwaysEndsIsNotAskedForEver() async {
        let (answers, visitors, _) = await ask(["one"], deaths: 100)
        #expect(answers == [nil] && visitors == 2)
    }

    @Test func nobodyWaitsForAServiceThatHangs() async {
        let (answers, visitors, _) = await ask(["one", "two"], hangs: 2)
        #expect(answers == ["one", "two"] && visitors == 3)
        let (none, all, _) = await ask(["one"], hangs: 100)
        #expect(none == [nil] && all == 4)
    }

    @Test func oneThatOnlyTakesItsTimeIsLeftAlone() async {
        let (answers, visitors, _) = await ask(["one", "two"], isSlow: true)
        #expect(answers == ["one", "two"] && visitors == 1)
    }

    @Test func usuallyOnceIsEnough() async {
        let (answers, visitors, losses) = await ask(["one", "two", "three"], deaths: 0)
        #expect(answers == ["one", "two", "three"] && visitors == 1 && losses == 0)
    }
}
