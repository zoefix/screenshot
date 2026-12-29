// Stands in for Screenshot and for Studio in test-update.py, and writes down when it starts and quits. The old version
// also installs an update the way Studio does, down to being asked to quit in the middle of it.

import AppKit

/// What the test wants, from the Info.plist.
func wish(_ key: String) -> String { Bundle.main.object(forInfoDictionaryKey: key) as? String ?? "" }

/// Several processes write to the same files, so each piece goes out in one call.
func append(_ data: Data, to name: String) {
    let file = open(wish("FixtureFolder") + "/" + name, O_WRONLY | O_APPEND | O_CREAT, 0o600)
    guard file >= 0 else { return }
    data.withUnsafeBytes { _ = write(file, $0.baseAddress, $0.count) }
    close(file)
}

func note(_ what: String, status: Int32 = 0) {
    let entry: [String: Any] = [
        "what": what, "status": status, "process": getpid(), "path": Bundle.main.bundlePath,
        "bundle": Bundle.main.bundleIdentifier ?? "", "version": wish("CFBundleShortVersionString"),
    ]
    if let line = try? JSONSerialization.data(withJSONObject: entry) { append(line + Data([0x0A]), to: "log.jsonl") }
}

final class Fixture: NSObject, NSApplicationDelegate {
    private let updater = Process()

    func applicationDidFinishLaunching(_ notification: Notification) {
        note("started")
        // Must not outlive a test that went wrong.
        DispatchQueue.main.asyncAfter(deadline: .now() + 120) { exit(9) }
        if !wish("FixtureRelease").isEmpty { installUpdate() }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        wish("FixtureIsBusy").isEmpty ? .terminateNow : .terminateCancel
    }

    func applicationWillTerminate(_ notification: Notification) {
        note("quit")
    }

    private func installUpdate() {
        let output = Pipe()
        var environment = ProcessInfo.processInfo.environment
        environment["SCREENSHOT_UPDATE_FEED"] = wish("FixtureFeed")
        updater.executableURL = Bundle.main.bundleURL.appending(path: "Contents/Helpers/screenshot-updater")
        updater.arguments = ["install", "--release", wish("FixtureRelease")]
        updater.environment = environment
        updater.standardOutput = output
        output.fileHandleForReading.readabilityHandler = { handle in
            let data = handle.availableData
            if data.isEmpty { handle.readabilityHandler = nil } else { append(data, to: "events.jsonl") }
        }
        updater.terminationHandler = { note("updater ended", status: $0.terminationStatus) }
        do { try updater.run() } catch { note("updater ended", status: -1) }
    }
}

@main
enum Main {
    @MainActor static func main() {
        let fixture = Fixture()
        NSApplication.shared.delegate = fixture
        withExtendedLifetime(fixture) { NSApplication.shared.run() }
    }
}
