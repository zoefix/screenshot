import AppKit
import ColorSync
import ScreenshotKit

/// What decides about a replay besides the user: the displays, and whether anybody can see them.
protocol ReplaySurroundings: AnyObject {
    /// The connected displays with names that stay the same when they come and go, the main one first.
    var displays: [(id: String, display: Display)] { get }
    /// The one with the pointer.
    var currentDisplay: String { get }
    /// The app may see the screen.
    var isAllowed: Bool { get }
    /// Neither asleep nor locked.
    var isAwake: Bool { get }
    /// Only as long as somebody wants to know.
    var isWatching: Bool { get set }
    var onChange: (() -> Void)? { get set }
}

final class ScreenSurroundings: ReplaySurroundings {
    var onChange: (() -> Void)?
    var isWatching = false {
        didSet {
            guard isWatching != oldValue else { return }
            (isAsleep, isLocked) = (false, false)
            observation = isWatching ? ScreenObservation { [weak self] in self?.happened($0) } : nil
        }
    }

    private var observation: ScreenObservation?
    private var isAsleep = false
    private var isLocked = false
    private var settling: Task<Void, Never>?

    var isAwake: Bool { !isAsleep && !isLocked }
    var isAllowed: Bool { ScreenPermission.isGranted }
    var displays: [(id: String, display: Display)] { NSScreen.screens.map { ($0.permanentID, $0.display) } }
    var currentDisplay: String { Desktop.screen(at: Desktop.pointer)?.permanentID ?? "" }

    private func happened(_ event: ScreenObservation.Event) {
        switch event {
        case .fellAsleep: isAsleep = true
        case .wokeUp: isAsleep = false
        case .locked: isLocked = true
        case .unlocked: isLocked = false
        case .displaysChanged:
            // Displays come and go in several steps, and only the last one counts.
            settling?.cancel()
            settling = Task {
                try? await Task.sleep(for: .seconds(1))
                if !Task.isCancelled { onChange?() }
            }
            return
        }
        onChange?()
    }
}

/// Tells what happens to the screen until it goes away.
private nonisolated final class ScreenObservation: NSObject {
    enum Event: Sendable { case fellAsleep, wokeUp, locked, unlocked, displaysChanged }

    private let handler: @MainActor @Sendable (Event) -> Void
    private var tokens: [(center: NotificationCenter, token: any NSObjectProtocol)] = []

    @MainActor
    init(_ handler: @escaping @MainActor @Sendable (Event) -> Void) {
        self.handler = handler
        super.init()
        let workspace = NSWorkspace.shared.notificationCenter
        let events: [(NotificationCenter, Notification.Name, Event)] = [
            (workspace, NSWorkspace.screensDidSleepNotification, .fellAsleep), (workspace, NSWorkspace.screensDidWakeNotification, .wokeUp),
            // Another user is at the Mac, and then this one again.
            (workspace, NSWorkspace.sessionDidResignActiveNotification, .locked),
            (workspace, NSWorkspace.sessionDidBecomeActiveNotification, .unlocked),
            (.default, NSApplication.didChangeScreenParametersNotification, .displaysChanged),
        ]
        tokens = events.map { center, name, event in
            (center, center.addObserver(forName: name, object: nil, queue: .main) { _ in MainActor.assumeIsolated { handler(event) } })
        }
        // This app is hardly ever the active one, and these would be held back until it is.
        let system = DistributedNotificationCenter.default(), immediately = DistributedNotificationCenter.SuspensionBehavior.deliverImmediately
        system.addObserver(
            self, selector: #selector(lock), name: Notification.Name("com.apple.screenIsLocked"), object: nil, suspensionBehavior: immediately)
        system.addObserver(
            self, selector: #selector(unlock), name: Notification.Name("com.apple.screenIsUnlocked"), object: nil, suspensionBehavior: immediately)
    }

    deinit {
        for (center, token) in tokens { center.removeObserver(token) }
        DistributedNotificationCenter.default().removeObserver(self)
    }

    @objc private func lock(_ notification: Notification) { tell(.locked) }
    @objc private func unlock(_ notification: Notification) { tell(.unlocked) }

    private func tell(_ event: Event) {
        let handler = handler
        Task { @MainActor in handler(event) }
    }
}

private extension NSScreen {
    /// Stays the same when the display is unplugged and connected again, unlike the number the system gives it.
    var permanentID: String {
        guard let id = CGDisplayCreateUUIDFromDisplayID(displayID)?.takeRetainedValue() else { return "" }
        return CFUUIDCreateString(nil, id) as String
    }
}
