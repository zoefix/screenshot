import AppKit

/// Opens an app by its full path. Opening "Screenshot" by name would start the one that comes with the system.
enum AppLauncher {
    static func open(_ app: URL) async throws {
        var attemptsLeft = 20
        while true {
            do {
                return try await openOnce(app)
            } catch {
                // The system refuses a second copy until it has noticed that the one that just quit is gone.
                attemptsLeft -= 1
                guard attemptsLeft > 0 else { throw error }
                try await Task.sleep(for: .milliseconds(250))
            }
        }
    }

    private static func openOnce(_ app: URL) async throws {
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, any Error>) in
            let configuration = NSWorkspace.OpenConfiguration()
            configuration.createsNewApplicationInstance = true
            configuration.activates = false
            configuration.addsToRecentItems = false
            configuration.promptsUserIfNeeded = false
            NSWorkspace.shared.openApplication(at: app, configuration: configuration) { _, error in
                if let error { continuation.resume(throwing: error) } else { continuation.resume() }
            }
        }
    }
}
