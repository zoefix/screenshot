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
        NSApp.setActivationPolicy(.accessory)
        NSApp.mainMenu = StudioMenu.make()
    }

    public func applicationDidFinishLaunching(_ notification: Notification) {
        windows.onCountChange = { [weak self] in self?.windowCountChanged(to: $0) }
        requests = StudioLink.observe { [weak self] in self?.windows.show($0) }
        windows.show(StudioLink.launchWindow)
    }

    public func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows { windows.show(.settings(.general)) }
        return false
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
