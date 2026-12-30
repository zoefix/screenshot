import Carbon.HIToolbox
import CoreGraphics
import Foundation
import ScreenshotKit
import Synchronization

/// Listens to the keyboard without being able to change anything, and hands on what a recording shows of it. Nothing of it is
/// kept. An event tap needs a run loop, and the service has none, so this one has a thread of its own.
final class KeyListener: @unchecked Sendable {
    private let translator: KeyTranslator
    private let report: @Sendable (KeyStroke) -> Void
    private let isStopped = Mutex(false)
    /// Set once, before the thread begins.
    private var tap: CFMachPort?
    /// Only for the thread.
    private var held = HotKey.Modifiers()

    /// Nil when the user does not allow it. This never asks.
    init?(_ shown: ShownKeys, report: @escaping @Sendable (KeyStroke) -> Void) {
        guard CGPreflightListenEventAccess() else { return nil }
        translator = KeyTranslator(shown: shown)
        self.report = report
        let events: [CGEventType] = [.keyDown, .flagsChanged]
        tap = CGEvent.tapCreate(
            tap: .cgSessionEventTap, place: .tailAppendEventTap, options: .listenOnly,
            eventsOfInterest: events.reduce(CGEventMask(0)) { $0 | 1 << CGEventMask($1.rawValue) },
            callback: { _, type, event, listener in
                // The thread keeps the listener for as long as it runs.
                if let listener { Unmanaged<KeyListener>.fromOpaque(listener).takeUnretainedValue().receive(type, event) }
                return Unmanaged.passUnretained(event)
            },
            userInfo: Unmanaged.passUnretained(self).toOpaque())
        guard tap != nil else { return nil }
        let thread = Thread { [self] in run() }
        thread.name = AppIdentity.recorderBundleID + ".keys"
        thread.qualityOfService = .userInteractive
        thread.start()
    }

    func stop() {
        isStopped.withLock { $0 = true }
        if let tap { CFMachPortInvalidate(tap) }
    }

    private func run() {
        guard let tap, let source = CFMachPortCreateRunLoopSource(nil, tap, 0) else { return }
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, .defaultMode)
        // Nothing wakes a run loop up when its last source is gone, so it has a look now and then.
        while !isStopped.withLock({ $0 }), CFRunLoopRunInMode(.defaultMode, 1, false) != .finished {}
    }

    private func receive(_ type: CGEventType, _ event: CGEvent) {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
            return
        }
        // While somebody types a password, not even the fact that a key was pressed is anybody's business.
        guard !IsSecureEventInputEnabled() else { return }
        let modifiers = HotKey.Modifiers(event.flags)
        if type == .flagsChanged {
            guard modifiers != held else { return }
            held = modifiers
            return pass { $0.held(modifiers) }
        }
        guard type == .keyDown, event.getIntegerValueField(.keyboardEventAutorepeat) == 0 else { return }
        let press = KeyPress(
            code: UInt16(clamping: event.getIntegerValueField(.keyboardEventKeycode)), modifiers: modifiers, characters: event.characters)
        pass { $0.stroke(for: press) }
    }

    /// The names of the keys depend on the keyboard layout, which the system only tells on the main queue.
    private func pass(_ translate: @escaping @Sendable (KeyTranslator) -> KeyStroke?) {
        DispatchQueue.main.async { [self] in
            guard !isStopped.withLock({ $0 }), let stroke = translate(translator) else { return }
            report(stroke)
        }
    }
}

private extension CGEvent {
    /// What the key types with the modifiers and the layout in use.
    var characters: String {
        var length = 0, text = [UniChar](repeating: 0, count: 8)
        keyboardGetUnicodeString(maxStringLength: text.count, actualStringLength: &length, unicodeString: &text)
        return String(utf16CodeUnits: text, count: min(length, text.count))
    }
}

private extension HotKey.Modifiers {
    init(_ flags: CGEventFlags) {
        self = []
        if flags.contains(.maskControl) { insert(.control) }
        if flags.contains(.maskAlternate) { insert(.option) }
        if flags.contains(.maskShift) { insert(.shift) }
        if flags.contains(.maskCommand) { insert(.command) }
    }
}
