import AppKit
import ScreenshotKit

enum Relauncher {
    /// Quits, and a tiny shell that waits for this process opens the same app again.
    static func relaunch() {
        let process = Process()
        process.executableURL = URL(filePath: "/bin/sh")
        // Paths and numbers are arguments, never part of the script.
        // The system may take a moment to notice that the old process is gone, so opening gets a few tries.
        let script = "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; for try in 1 2 3 4 5; do sleep 0.3; /usr/bin/open -n \"$2\" && exit; done"
        process.arguments = ["-c", script, "sh", String(ProcessInfo.processInfo.processIdentifier), AppIdentity.appBundle.bundleURL.path]
        do {
            try process.run()
            NSApp.terminate(nil)
        } catch {
            Log.app.error("Relaunch: \(error.localizedDescription, privacy: .public)")
        }
    }
}
