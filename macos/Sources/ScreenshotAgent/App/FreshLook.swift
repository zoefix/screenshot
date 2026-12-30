import Foundation

/// Lets a fresh process of this app look what macOS allows: one that is running keeps the answer that it got first.
enum FreshLook {
    private nonisolated static let yes: Int32 = 0, no: Int32 = 1

    /// Nil when nobody could look. `argument` tells the new process what this is about.
    static func answer(to argument: String) async -> Bool? {
        guard let executable = Bundle.main.executableURL else { return nil }
        return await withCheckedContinuation { (continuation: CheckedContinuation<Bool?, Never>) in
            let process = Process()
            process.executableURL = executable
            process.arguments = [argument]
            process.terminationHandler = { process in
                switch (process.terminationReason, process.terminationStatus) {
                case (.exit, Self.yes): continuation.resume(returning: true)
                case (.exit, Self.no): continuation.resume(returning: false)
                default: continuation.resume(returning: nil)
                }
            }
            do { try process.run() } catch { continuation.resume(returning: nil) }
        }
    }

    /// What a process does that was started only to look.
    static func answerIfAsked(_ argument: String, _ isAllowed: () -> Bool) {
        guard CommandLine.arguments.contains(argument) else { return }
        exit(isAllowed() ? yes : no)
    }
}
