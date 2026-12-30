import AppKit

/// What goes on around a page that turns by itself. Places are in desktop points.
protocol ScrollSurroundings: AnyObject {
    var pointer: CGPoint { get }
    /// The number of the window that a click at this place would hit, which is also the one that the wheel turns. 0 stands for all windows of
    /// this app: they are in no picture, but the wheel must not turn them.
    func window(at place: CGPoint) -> Int
    /// The process that it belongs to. Nil when it is gone already.
    func owner(of window: Int) -> pid_t?
    /// Somebody has turned the wheel or pressed a button of the mouse at this place, in any other app.
    var onTouch: ((CGPoint) -> Void)? { get set }
    /// Only as long as somebody wants to know.
    var isWatching: Bool { get set }
}

/// The real mouse and the real windows.
final class SystemScrollSurroundings: ScrollSurroundings {
    var onTouch: ((CGPoint) -> Void)?
    var isWatching = false { didSet { if isWatching != oldValue { watch() } } }

    private var monitor: Any?

    var pointer: CGPoint { Desktop.pointer }

    func window(at place: CGPoint) -> Int {
        let number = NSWindow.windowNumber(at: Desktop.flipped(place), belowWindowWithWindowNumber: 0)
        return NSApplication.shared.window(withWindowNumber: number) == nil ? number : 0
    }

    func owner(of window: Int) -> pid_t? {
        let entries = CGWindowListCopyWindowInfo(.optionIncludingWindow, CGWindowID(clamping: window)) as? [[CFString: Any]]
        return entries?.first?[kCGWindowOwnerPID] as? pid_t
    }

    private func watch() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        guard isWatching else { return }
        // Events of the mouse need no permission, unlike those of the keyboard.
        let events: NSEvent.EventTypeMask = [.scrollWheel, .leftMouseDown, .rightMouseDown, .otherMouseDown]
        monitor = NSEvent.addGlobalMonitorForEvents(matching: events) { [weak self] event in self?.happened(event) }
    }

    private func happened(_ event: NSEvent) {
        if event.type == .scrollWheel {
            // A page may still glide after the fingers have left, and fingers that only rest on the trackpad turn nothing.
            guard event.momentumPhase.isEmpty, event.scrollingDeltaX != 0 || event.scrollingDeltaY != 0 else { return }
        }
        // The system remembers who has sent an event. Without a window the place is one on the screen.
        let sent = event.cgEvent, isOwn = sent?.getIntegerValueField(.eventSourceUnixProcessID) == Int64(getpid())
        if !isOwn { onTouch?(sent?.location ?? Desktop.flipped(event.locationInWindow)) }
    }
}
