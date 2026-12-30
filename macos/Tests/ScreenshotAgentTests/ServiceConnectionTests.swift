import Export
import Foundation
import Synchronization
import Testing
@testable import ScreenshotAgent

@objc private nonisolated protocol Echo {
    func echo(_ text: String, reply: @escaping @Sendable (String) -> Void)
}

/// A service in this process. It cuts off the first connections instead of answering, as if it had ended at that moment.
private nonisolated final class EchoService: NSObject, NSXPCListenerDelegate, Sendable {
    private nonisolated final class Answering: NSObject, Echo {
        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) { reply(text) }
    }

    private nonisolated final class Ending: NSObject, Echo {
        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) { NSXPCConnection.current()?.invalidate() }
    }

    private let deaths: Int
    private let visits = Mutex(0)

    init(deaths: Int) { self.deaths = deaths }

    var visitors: Int { visits.withLock { $0 } }

    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        let number = visits.withLock { visits in
            visits += 1
            return visits
        }
        connection.exportedInterface = NSXPCInterface(with: (any Echo).self)
        connection.exportedObject = number <= deaths ? Ending() : Answering()
        connection.resume()
        return true
    }
}

@Suite(.timeLimit(.minutes(1))) struct ServiceConnectionTests {
    private func ask(_ words: [String], deaths: Int) async -> (answers: [String?], visitors: Int, losses: Int) {
        let service = EchoService(deaths: deaths), listener = NSXPCListener.anonymous(), losses = Mutex(0)
        listener.delegate = service
        listener.resume()
        defer { listener.invalidate() }
        let endpoint = listener.endpoint
        let connection = ServiceConnection<any Echo>((any Echo).self, onLost: { losses.withLock { $0 += 1 } }) {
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

    @Test func usuallyOnceIsEnough() async {
        let (answers, visitors, losses) = await ask(["one", "two", "three"], deaths: 0)
        #expect(answers == ["one", "two", "three"] && visitors == 1 && losses == 0)
    }
}
