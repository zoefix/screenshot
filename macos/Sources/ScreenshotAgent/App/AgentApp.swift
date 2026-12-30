import AppKit

public enum AgentApp {
    public static func run() -> Never {
        FreshLook.answerIfAsked(ScreenPermission.statusArgument) { ScreenPermission.isGranted }
        FreshLook.answerIfAsked(ScrollPermission.statusArgument) { ScrollPermission.isGranted }
        KeyMode.answerIfAsked()
        Diagnosis.runIfAsked()
        leaveIfRunning()
        let app = NSApplication.shared, delegate = AgentDelegate()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        withExtendedLifetime(delegate) { app.run() }
        exit(0)
    }

    /// One copy per user. The system's own switch for this would keep a second user of the Mac out as well.
    private static func leaveIfRunning() {
        guard let identifier = Bundle.main.bundleIdentifier else { return }
        let own = ProcessInfo.processInfo.processIdentifier
        let others = NSRunningApplication.runningApplications(withBundleIdentifier: identifier).filter {
            $0.processIdentifier != own && !$0.isTerminated
        }
        guard let running = others.first else { return }
        running.activate()
        exit(0)
    }
}
