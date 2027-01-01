import Foundation
import Synchronization

/// Notices that nothing goes on any more. Then it shows where everything is and ends the program, because whoever gives up
/// on it later learns nothing.
nonisolated final class Watchdog: Sendable {
    /// Much longer than any step takes, even on the slowest machine.
    private static let patience = Duration.seconds(90)

    /// What is being waited for, and since when. Nil while nothing has to happen.
    private let wait = Mutex<(step: String, start: ContinuousClock.Instant)?>(nil)

    init() {
        Thread.detachNewThread { [weak self] in
            while let self {
                if let step = self.overdue { Self.giveUp(at: step) }
                Thread.sleep(forTimeInterval: 2)
            }
        }
    }

    func begin(_ step: String) { wait.withLock { $0 = (step, .now) } }

    func rest() { wait.withLock { $0 = nil } }

    private var overdue: String? {
        wait.withLock { wait in wait.flatMap { ContinuousClock.now - $0.start > Self.patience ? $0.step : nil } }
    }

    private static func giveUp(at step: String) -> Never {
        print("FAIL stuck at \(step)")
        let sample = Process()
        sample.executableURL = URL(filePath: "/usr/bin/sample")
        sample.arguments = ["\(getpid())", "1", "-mayDie"]
        try? sample.run()
        sample.waitUntilExit()
        exit(3)
    }
}
