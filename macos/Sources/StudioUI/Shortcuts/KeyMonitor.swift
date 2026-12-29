import AppKit
import ScreenshotKit

/// Passes everything typed in this app on to a recorder. A click or another window ends the recording.
final class KeyMonitor {
    private weak var recorder: ShortcutRecorder?
    private var monitor: Any?
    private var focus: (any NSObjectProtocol)?

    /// Listens until the returned closure is called.
    static func listen(for recorder: ShortcutRecorder) -> () -> Void {
        let monitor = KeyMonitor(recorder)
        return { monitor.stop() }
    }

    private init(_ recorder: ShortcutRecorder) {
        self.recorder = recorder
        let events: NSEvent.EventTypeMask = [.keyDown, .flagsChanged, .leftMouseDown, .rightMouseDown, .otherMouseDown]
        monitor = NSEvent.addLocalMonitorForEvents(matching: events) { [self] event in handle(event) }
        focus = NotificationCenter.default.addObserver(
            forName: NSWindow.didResignKeyNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.recorder?.stop() }
        }
    }

    private func handle(_ event: NSEvent) -> NSEvent? {
        guard let recorder else { return finish(with: event) }
        switch event.type {
        case .keyDown: return recorder.press(HotKey(event)) ? nil : event
        case .flagsChanged: recorder.hold(HotKey.Modifiers(event.modifierFlags))
        default: recorder.stop()
        }
        return event
    }

    private func stop() {
        recorder = nil
        if let focus { NotificationCenter.default.removeObserver(focus) }
        focus = nil
    }

    /// The new shortcut may still be held down. Repeated by the keyboard, a ⌘W would close the window.
    private func finish(with event: NSEvent) -> NSEvent? {
        if event.type == .keyDown, event.isARepeat { return nil }
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        return event
    }
}

nonisolated extension HotKey {
    init(_ event: NSEvent) {
        self.init(keyCode: event.keyCode, modifiers: Modifiers(event.modifierFlags))
    }

    /// The names of the keys instead of their symbols, for VoiceOver.
    var spokenText: String { (modifiers.names + displayParts.suffix(1)).joined(separator: " ") }
}

nonisolated extension HotKey.Modifiers {
    private static let all: [(Self, symbol: String, name: String)] = [
        (.control, "⌃", "Control"), (.option, "⌥", "Option"), (.shift, "⇧", "Shift"), (.command, "⌘", "Command"),
    ]

    init(_ flags: NSEvent.ModifierFlags) {
        self = []
        if flags.contains(.control) { insert(.control) }
        if flags.contains(.option) { insert(.option) }
        if flags.contains(.shift) { insert(.shift) }
        if flags.contains(.command) { insert(.command) }
    }

    /// In the system's order.
    var symbols: String { Self.all.filter { contains($0.0) }.map(\.symbol).joined() }
    fileprivate var names: [String] { Self.all.filter { contains($0.0) }.map(\.name) }
}
