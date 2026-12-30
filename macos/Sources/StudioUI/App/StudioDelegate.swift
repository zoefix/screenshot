import AppKit
import ScreenshotKit

/// Opens the window Studio was started for, later any other it is asked for, and quits soon after the last one closed.
public final class StudioDelegate: NSObject, NSApplicationDelegate {
    private static let quitDelay: TimeInterval = 3

    private lazy var windows = StudioWindows()
    private var requests: AnyObject?
    private var quitTimer: Timer?

    public override init() { super.init() }

    public func applicationWillFinishLaunching(_ notification: Notification) {
        // Only the app around this one has the icon in all of its looks, which take two megabytes.
        let icon = NSWorkspace.shared.icon(forFile: AppIdentity.appBundle.bundlePath)
        icon.size = NSSize(width: 256, height: 256)
        NSApp.applicationIconImage = icon
        NSApp.setActivationPolicy(StudioWindows.isWorkplace(StudioLink.launchWindow) ? .regular : .accessory)
        NSApp.mainMenu = StudioMenu.make(for: windows)
    }

    public func applicationDidFinishLaunching(_ notification: Notification) {
        windows.onCountChange = { [weak self] in self?.windowCountChanged(to: $0) }
        requests = StudioLink.observe { [weak self] in self?.windows.show($0) }
        windows.show(StudioLink.launchWindow)
    }

    /// A click on the icon in the Dock. AppKit brings back a window that was put there.
    public func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        guard windows.isEmpty else { return true }
        windows.show(.settings(.general))
        return false
    }

    public func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard windows.hasChanges else { return .terminateNow }
        Task {
            await windows.saveChanges()
            NSApp.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    public func applicationWillTerminate(_ notification: Notification) { windows.endEverything() }

    private func windowCountChanged(to count: Int) {
        quitTimer?.invalidate()
        quitTimer = nil
        guard count == 0 else { return }
        quitTimer = Timer.scheduledTimer(withTimeInterval: Self.quitDelay, repeats: false) { _ in
            MainActor.assumeIsolated { NSApp.terminate(nil) }
        }
    }
}
