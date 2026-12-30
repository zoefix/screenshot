import Foundation
import Synchronization
import Testing
@testable import ReaderKit

@Suite(.timeLimit(.minutes(1))) struct RequestQueueTests {
    /// What the requests have done, in order.
    private final class Diary: Sendable {
        private let lines = Mutex<[String]>([])

        var all: [String] { lines.withLock { $0 } }
        func note(_ line: String) { lines.withLock { $0.append(line) } }

        /// The time limit of the suite ends this if nothing else does.
        func wait(for line: String) async throws {
            while !all.contains(line) { try await Task.sleep(for: .milliseconds(2)) }
        }
    }

    private let diary = Diary()
    private let queue = RequestQueue(lifetime: Lifetime(end: {}))

    @Test func oneRequestAfterTheOther() async {
        let requests = (0..<4).map { number in
            queue.add(priority: number.isMultiple(of: 2) ? .background : .userInitiated) { [diary] _ in
                diary.note("begin \(number)")
                try? await Task.sleep(for: .milliseconds(20 - 5 * number))
                diary.note("end \(number)")
            }
        }
        for request in requests { await request.value }
        #expect(diary.all == (0..<4).flatMap { ["begin \($0)", "end \($0)"] })
    }

    @Test func aCancelledRequestLetsTheNextOneIn() async {
        let first = queue.add(priority: .userInitiated) { [diary] _ in
            // Ends early when it is cancelled.
            try? await Task.sleep(for: .seconds(600))
            diary.note(Task.isCancelled ? "cancelled" : "done")
        }
        let second = queue.add(priority: .userInitiated) { [diary] _ in
            diary.note(Task.isCancelled ? "cancelled" : "done")
        }
        first.cancel()
        await second.value
        #expect(diary.all == ["cancelled", "done"])
    }

    @Test func aRequestThatNobodyNeedsStillWaitsForItsTurn() async throws {
        let first = queue.add(priority: .userInitiated) { [diary] _ in
            diary.note("begin")
            try? await Task.sleep(for: .milliseconds(80))
            diary.note("end")
        }
        try await diary.wait(for: "begin")
        let second = queue.add(priority: .userInitiated) { [diary] _ in diary.note("second") }
        let third = queue.add(priority: .userInitiated) { [diary] _ in diary.note("third") }
        second.cancel()
        for request in [first, second, third] { await request.value }
        #expect(diary.all == ["begin", "end", "second", "third"])
    }

    @Test func waitingForAModelHoldsUpNobody() async throws {
        let translation = queue.add(priority: .userInitiated) { [diary] turn in
            diary.note("read")
            turn.end()
            turn.end()
            try? await Task.sleep(for: .seconds(600))
            diary.note("stopped")
        }
        let reading = queue.add(priority: .background) { [diary] _ in diary.note("next") }
        let last = queue.add(priority: .userInitiated) { [diary] _ in diary.note("last") }
        await reading.value
        await last.value
        #expect(diary.all == ["read", "next", "last"])
        translation.cancel()
        await translation.value
        #expect(diary.all.last == "stopped")
    }

    @Test func someWorkGoesOnBesideTheOthers() async throws {
        let first = queue.add(priority: .userInitiated) { [diary] _ in
            try? await diary.wait(for: "beside")
            diary.note("first")
        }
        await queue.addAside(priority: .userInitiated) { [diary] in diary.note("beside") }.value
        await first.value
        #expect(diary.all == ["beside", "first"])
    }

    /// Whatever waits for an answer keeps the process alive, and it ends with the last one of them.
    @Test func theProcessStaysAsLongAsSomebodyWaits() async throws {
        let end = Diary(), queue = RequestQueue(lifetime: Lifetime(limits: Lifetime.Limits(rest: 0.05)) { end.note("end") })
        let translation = queue.add(priority: .userInitiated) { [diary] turn in
            turn.end()
            try? await diary.wait(for: "answer")
        }
        await queue.addAside(priority: .userInitiated) {}.value
        try await Task.sleep(for: .milliseconds(150))
        #expect(end.all.isEmpty)
        diary.note("answer")
        await translation.value
        try await end.wait(for: "end")
    }
}
