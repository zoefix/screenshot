import Foundation
import Synchronization
import Testing
@testable import ReaderKit

@Suite(.timeLimit(.minutes(1))) struct LifetimeTests {
    /// Stands for the end of the process.
    private final class End: Sendable {
        private let isOver = Mutex(false)

        var hasCome: Bool { isOver.withLock { $0 } }
        func come() { isOver.withLock { $0 = true } }

        /// The time limit of the test ends this if nothing else does.
        func wait() async throws {
            while !hasCome { try await Task.sleep(for: .milliseconds(5)) }
        }
    }

    private let end = End()

    /// Everything that is not a part of a test takes much too long.
    private func makeLifetime(rest: Double = 600, work: Double = 600, farewell: Double = 600) -> Lifetime {
        Lifetime(limits: Lifetime.Limits(rest: rest, work: work, farewell: farewell)) { [end] in end.come() }
    }

    @Test func endsAfterTheLastConnection() async throws {
        makeLifetime(rest: 0.05).touch()
        try await end.wait()
    }

    @Test func staysWhileARequestIsAtWork() async throws {
        let lifetime = makeLifetime(rest: 0.05)
        lifetime.begin()
        lifetime.begin()
        lifetime.finish()
        lifetime.touch()
        try await Task.sleep(for: .milliseconds(300))
        #expect(!end.hasCome)
        lifetime.finish()
        try await end.wait()
    }

    @Test func endsWhenThereIsNoProgress() async throws {
        let lifetime = makeLifetime(work: 1)
        lifetime.begin()
        var last = ContinuousClock.now, longest = Duration.zero
        for _ in 0..<15 {
            try await Task.sleep(for: .milliseconds(100))
            longest = max(longest, last.duration(to: .now))
            last = .now
            lifetime.progress()
        }
        // A busy virtual machine may sleep for so long that ending is right.
        #expect(!end.hasCome || longest > .milliseconds(950))
        try await end.wait()
    }

    @Test func endsWhenNobodyWaitsButItGoesOn() async throws {
        let lifetime = makeLifetime(farewell: 0.05)
        lifetime.begin()
        lifetime.abandon()
        // Neither of these is a reason to wait any longer.
        lifetime.begin()
        lifetime.touch()
        try await end.wait()
    }

    /// Whoever waits for a model that thinks for long is not to be interrupted, whatever else happens in the meantime.
    @Test func theLongestWaitCounts() async throws {
        let lifetime = makeLifetime(work: 0.05, farewell: 0.05), start = ContinuousClock.now
        lifetime.begin()
        lifetime.begin()
        lifetime.wait(1)
        lifetime.wait(0.1)
        lifetime.progress()
        lifetime.abandon()
        lifetime.finish()
        try await end.wait()
        #expect(ContinuousClock.now - start > .milliseconds(990))
    }

    @Test func nobodyWaitsForTheOnlyOneThatIsGone() async throws {
        let lifetime = makeLifetime(farewell: 0.05)
        lifetime.begin()
        lifetime.wait(600)
        lifetime.abandon()
        try await end.wait()
    }

    @Test func aWaitEndsWithItsRequest() async throws {
        let lifetime = makeLifetime(rest: 0.05)
        lifetime.begin()
        lifetime.wait(600)
        lifetime.finish()
        try await end.wait()
    }

    @Test func endsWithTheApp() async throws {
        let app = Process()
        app.executableURL = URL(filePath: "/bin/sleep")
        app.arguments = ["600"]
        try app.run()
        defer { app.terminate() }
        let lifetime = makeLifetime()
        lifetime.follow(app.processIdentifier)
        lifetime.follow(app.processIdentifier)
        try await Task.sleep(for: .milliseconds(100))
        #expect(!end.hasCome)
        app.terminate()
        try await end.wait()
        withExtendedLifetime(lifetime) {}
    }
}
