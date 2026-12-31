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
    /// How often it was asked for something, on any connection.
    private final class Questions: Sendable {
        private let count = Mutex(0)
        var all: Int { count.withLock { $0 } }
        func add() { count.withLock { $0 += 1 } }
    }

    private nonisolated final class Answering: NSObject, Echo {
        private let questions: Questions
        init(_ questions: Questions) { self.questions = questions }

        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) {
            questions.add()
            reply(text)
        }
        func ping(reply: @escaping @Sendable () -> Void) { reply() }
    }

    private nonisolated final class Ending: NSObject, Echo {
        private let questions: Questions
        init(_ questions: Questions) { self.questions = questions }

        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) {
            questions.add()
            NSXPCConnection.current()?.invalidate()
        }
        func ping(reply: @escaping @Sendable () -> Void) {}
    }

    /// Never answers, or takes its time and tells that it is there. The connection forgets about replies that are gone, so it keeps them.
    private nonisolated final class Hanging: NSObject, Echo, Sendable {
        private let questions: Questions, isAlive: Bool
        private let replies = Mutex<[@Sendable (String) -> Void]>([]), pings = Mutex<[@Sendable () -> Void]>([])

        init(_ questions: Questions, isAlive: Bool) { (self.questions, self.isAlive) = (questions, isAlive) }

        func echo(_ text: String, reply: @escaping @Sendable (String) -> Void) {
            questions.add()
            replies.withLock { $0.append(reply) }
            guard isAlive else { return }
            DispatchQueue.global().asyncAfter(deadline: .now() + 1) { [self] in replies.withLock { $0.removeLast() }(text) }
        }

        func ping(reply: @escaping @Sendable () -> Void) { if isAlive { reply() } else { pings.withLock { $0.append(reply) } } }
    }

    private let deaths: Int, hangs: Int, isSlow: Bool
    private let visits = Mutex(0), questions = Questions()

    init(deaths: Int, hangs: Int = 0, isSlow: Bool = false) { (self.deaths, self.hangs, self.isSlow) = (deaths, hangs, isSlow) }

    var asked: Int { questions.all }

    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        let number = visits.withLock { visits in
            visits += 1
            return visits
        }
        connection.exportedInterface = NSXPCInterface(with: (any Echo).self)
        connection.exportedObject = if number <= deaths {
            Ending(questions)
        } else if isSlow || number <= hangs {
            Hanging(questions, isAlive: isSlow)
        } else {
            Answering(questions)
        }
        connection.resume()
        return true
    }
}

@Suite(.timeLimit(.minutes(1))) struct ServiceConnectionTests {
    private func ask(
        _ words: [String], deaths: Int = 0, hangs: Int = 0, isSlow: Bool = false, limit: Double? = nil
    ) async -> (answers: [String?], asked: Int, losses: Int) {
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
            answers.append(try? await connection.call(within: limit) { (echo: any Echo, answer: SingleAnswer<String>) in
                echo.echo(word) { answer.succeed($0) }
            })
        }
        return (answers, service.asked, losses.withLock { $0 })
    }

    @Test func aServiceThatHasJustEndedIsAskedOnceMore() async {
        let (answers, asked, losses) = await ask(["one", "two"], deaths: 1)
        #expect(answers == ["one", "two"] && asked == 3 && losses == 0)
    }

    @Test func oneThatAlwaysEndsIsNotAskedForEver() async {
        let (answers, asked, _) = await ask(["one"], deaths: 100)
        #expect(answers == [nil] && asked == 2)
    }

    @Test func nobodyWaitsForAServiceThatHangs() async {
        let (answers, asked, _) = await ask(["one", "two"], hangs: 2)
        #expect(answers == ["one", "two"] && asked == 4)
        let (none, all, _) = await ask(["one"], hangs: 100)
        #expect(none == [nil] && all == 4)
    }

    @Test func oneThatOnlyTakesItsTimeIsLeftAlone() async {
        let (answers, asked, _) = await ask(["one", "two"], isSlow: true)
        #expect(answers == ["one", "two"] && asked == 2)
    }

    @Test func whoeverIsThereMayBeStuckAllTheSame() async {
        let (answers, asked, _) = await ask(["one"], isSlow: true, limit: 0.3)
        #expect(answers == [nil] && asked == 2)
    }

    @Test func usuallyOnceIsEnough() async {
        let (answers, asked, losses) = await ask(["one", "two", "three"])
        #expect(answers == ["one", "two", "three"] && asked == 3 && losses == 0)
    }
}
