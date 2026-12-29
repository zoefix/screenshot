import AppKit
import ScreenshotKit

/// The processes of one installed app. The system has a Screenshot.app of its own and there may be other copies of
/// this one, so they are told apart by bundle identifier and path, never by name.
struct RunningCopies: Sendable {
    private let app: URL

    init(of app: URL) {
        self.app = app
    }

    var isAppRunning: Bool { !processes(AppIdentity.bundleID, at: app).isEmpty }

    /// Asks the app and Studio to quit and waits until both have. Neither is forced: whoever refuses is in the middle
    /// of something, and then the update has to wait.
    func quit(within limit: Duration = .seconds(15)) async throws {
        let studio = app.appending(path: "Contents/Helpers/Screenshot Studio.app", directoryHint: .isDirectory)
        let copies = processes(AppIdentity.studioBundleID, at: studio) + processes(AppIdentity.bundleID, at: app)
        let deadline = ContinuousClock.now + limit
        for copy in copies { copy.terminate() }
        while copies.contains(where: { Self.isAlive($0.processIdentifier) }) {
            guard ContinuousClock.now < deadline else { throw UpdateError(.unknown, "The app did not quit in time") }
            try await Task.sleep(for: .milliseconds(100))
        }
    }

    private func processes(_ identifier: String, at bundle: URL) -> [NSRunningApplication] {
        NSRunningApplication.runningApplications(withBundleIdentifier: identifier).filter { process in
            guard let path = process.bundleURL, Self.isAlive(process.processIdentifier) else { return false }
            return path.resolvingSymlinksInPath().pathComponents == bundle.resolvingSymlinksInPath().pathComponents
        }
    }

    /// `NSRunningApplication` only learns of an exit when the main run loop turns, the kernel knows at once.
    private static func isAlive(_ process: pid_t) -> Bool {
        process > 0 && (kill(process, 0) == 0 || errno == EPERM)
    }
}
