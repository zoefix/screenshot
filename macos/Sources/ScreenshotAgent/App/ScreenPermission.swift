import AppKit
import ScreenshotKit

/// The screen recording permission of this app.
enum ScreenPermission {
    static let statusArgument = "--permission-status"

    static var isGranted: Bool { CGPreflightScreenCaptureAccess() }

    static func request() { CGRequestScreenCaptureAccess() }

    /// A running process keeps the answer it got first, so a fresh one has to look.
    static func refresh(_ preferences: Preferences) async {
        let isGranted = isGranted ? true : await freshAnswer()
        if preferences[Key.screenPermission] != isGranted { preferences[Key.screenPermission] = isGranted }
    }

    /// What this executable does when it was started only to look.
    static func answerIfAsked() {
        guard CommandLine.arguments.contains(statusArgument) else { return }
        exit(CGPreflightScreenCaptureAccess() ? 0 : 1)
    }

    private static func freshAnswer() async -> Bool {
        guard let executable = Bundle.main.executableURL else { return false }
        return await withCheckedContinuation { continuation in
            let process = Process()
            process.executableURL = executable
            process.arguments = [statusArgument]
            process.terminationHandler = { continuation.resume(returning: $0.terminationStatus == 0) }
            do { try process.run() } catch { continuation.resume(returning: false) }
        }
    }
}
