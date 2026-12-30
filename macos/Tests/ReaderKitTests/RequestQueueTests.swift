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
    }

    private let diary = Diary()
    private let queue = RequestQueue(lifetime: Lifetime(end: {}))

    @Test func oneRequestAfterTheOther() async {
        let requests = (0..<4).map { number in
            queue.add(priority: number.isMultiple(of: 2) ? .background : .userInitiated) { [diary] in
                diary.note("begin \(number)")
                try? await Task.sleep(for: .milliseconds(20 - 5 * number))
                diary.note("end \(number)")
            }
        }
        for request in requests { await request.value }
        #expect(diary.all == (0..<4).flatMap { ["begin \($0)", "end \($0)"] })
    }

    @Test func aCancelledRequestLetsTheNextOneIn() async {
        let first = queue.add(priority: .userInitiated) { [diary] in
            // Ends early when it is cancelled.
            try? await Task.sleep(for: .seconds(600))
            diary.note(Task.isCancelled ? "cancelled" : "done")
        }
        let second = queue.add(priority: .userInitiated) { [diary] in
            diary.note(Task.isCancelled ? "cancelled" : "done")
        }
        first.cancel()
        await second.value
        #expect(diary.all == ["cancelled", "done"])
    }
}
