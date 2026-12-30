import Foundation
import IOSurface
import ScreenshotKit
import Synchronization
import Testing
@testable import ScreenshotAgent

/// Listens to a reader. Whoever waits for `heard` knows that everything on the way has taken notice.
private nonisolated final class Witness: NSObject, TranslateObserver, Sendable {
    let heard = DispatchSemaphore(value: 0)

    func found(page: Data) {}
    func lettered(_ atlas: IOSurface, blocks: Data) {}
    func refining() { heard.signal() }
}

/// A reader in this process. It hangs up on its first visitors instead of answering, as if it had ended at that moment.
private nonisolated final class BriefReader: NSObject, NSXPCListenerDelegate, Sendable {
    private nonisolated final class Session: NSObject, ReaderProtocol, Sendable {
        private let isEnding: Bool
        private let witness: Witness?

        init(isEnding: Bool, witness: Witness?) {
            self.isEnding = isEnding
            self.witness = witness
        }

        func translate(
            _ surface: IOSurface, job: Data, questions: FileHandle?, answers: FileHandle?, reply: @escaping @Sendable (Data?, String?) -> Void
        ) {
            guard isEnding, let connection = NSXPCConnection.current() else { return reply(job, nil) }
            if let witness {
                (connection.remoteObjectProxy as? any TranslateObserver)?.refining()
                _ = witness.heard.wait(timeout: .now() + 20)
            }
            connection.invalidate()
        }

        func read(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) { reply(nil, nil) }
        func prepare(step: Int, reply: @escaping @Sendable (Bool) -> Void) { reply(true) }
        func letter(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (IOSurface?, Data?, String?) -> Void) { reply(nil, nil, nil) }
        func check(_ access: Data, reply: @escaping @Sendable (Data?) -> Void) { reply(nil) }
    }

    private let deaths: Int
    private let witness: Witness?
    private let visits = Mutex(0)

    /// With a `witness` it says something first.
    init(deaths: Int, witness: Witness?) {
        self.deaths = deaths
        self.witness = witness
    }

    var visitors: Int { visits.withLock { $0 } }

    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        let number = visits.withLock { visits in
            visits += 1
            return visits
        }
        connection.exportedInterface = NSXPCInterface(with: (any ReaderProtocol).self)
        connection.exportedObject = Session(isEnding: number <= deaths, witness: witness)
        connection.remoteObjectInterface = NSXPCInterface(with: (any TranslateObserver).self)
        connection.resume()
        return true
    }
}

@Suite(.timeLimit(.minutes(1))) struct ReaderRequestTests {
    private nonisolated static func ask(deaths: Int, tells: Bool = false) async -> (answer: Data?, visitors: Int) {
        let witness = Witness(), service = BriefReader(deaths: deaths, witness: tells ? witness : nil), listener = NSXPCListener.anonymous()
        listener.delegate = service
        listener.resume()
        defer { listener.invalidate() }
        let endpoint = listener.endpoint, surface = solidPicture(2, 2, 0).surface
        let answer = try? await ReaderRequest.send(observer: witness, connect: { NSXPCConnection(listenerEndpoint: endpoint) }) {
            (reader: any ReaderProtocol, answer: FirstAnswer<Data>) in
            reader.translate(surface, job: Data([7]), questions: nil, answers: nil, reply: answer.reply)
        }
        return (answer, service.visitors)
    }

    @Test func aReaderThatHasJustEndedIsAskedOnceMore() async {
        let (answer, visitors) = await Self.ask(deaths: 1)
        #expect(answer == Data([7]) && visitors == 2)
    }

    @Test func oneThatAlwaysEndsIsNotAskedForEver() async {
        let (answer, visitors) = await Self.ask(deaths: 100)
        #expect(answer == nil && visitors == 2)
    }

    /// A part of the work is on the screen already, and a model may have been paid for it.
    @Test func oneThatHasToldSomethingDoesNotBeginAgain() async {
        let (answer, visitors) = await Self.ask(deaths: 1, tells: true)
        #expect(answer == nil && visitors == 1)
    }
}
