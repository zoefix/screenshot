import AppKit

/// The app that the user was in when another program has opened an address. That often brings this app to the front as well, and in a picture
/// the windows of the other one would look asleep.
enum FrontApp {
    private static let moment = Duration.milliseconds(10)

    /// Makes it the active one again, and waits until that is to be seen.
    static func giveBack() async {
        // The address may be here a little earlier than the front.
        for _ in 0..<12 where !NSApp.isActive { try? await Task.sleep(for: moment) }
        // This app has no menu bar, so it still belongs to the other one.
        guard NSApp.isActive, let app = NSWorkspace.shared.menuBarOwningApplication, app.processIdentifier != getpid() else { return }
        NSApp.yieldActivation(to: app)
        guard app.activate(from: .current, options: []) else { return }
        for _ in 0..<30 where NSApp.isActive { try? await Task.sleep(for: moment) }
        try? await Task.sleep(for: moment * 6)
    }
}
