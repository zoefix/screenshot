import Carbon.HIToolbox
import ScreenshotKit

/// Global shortcuts through Carbon's hot keys, the only way that needs no permission.
final class ShortcutCenter {
    enum Slot: UInt32, CaseIterable {
        case capture = 1, screen, window, lastArea, delayed, systemScreen, systemArea, text, record, translate, replay, systemPanel
    }

    var onPress: ((Slot) -> Void)?
    /// Shortcuts another app holds exclusively.
    private(set) var refused: Set<Slot> = []

    private let preferences: Preferences
    private var registered: [Slot: EventHotKeyRef] = [:]
    private var handler: EventHandlerRef?
    private var isSuspended = false
    private static let signature: OSType = 0x5343_5348 // "SCSH"

    init(preferences: Preferences) {
        self.preferences = preferences
        installHandler()
    }

    func reload() {
        for reference in registered.values { UnregisterEventHotKey(reference) }
        registered = [:]
        refused = []
        guard !isSuspended else { return }
        for (slot, key) in wanted {
            var reference: EventHotKeyRef?
            let id = EventHotKeyID(signature: Self.signature, id: slot.rawValue)
            let status = RegisterEventHotKey(UInt32(key.keyCode), key.carbonModifiers, id, GetEventDispatcherTarget(), 0, &reference)
            if status == noErr, let reference {
                registered[slot] = reference
            } else {
                refused.insert(slot)
                Log.app.notice("Shortcut \(slot.rawValue) was refused: \(status)")
            }
        }
    }

    func suspend() {
        isSuspended = true
        reload()
    }

    func resume() {
        isSuspended = false
        reload()
    }

    private var wanted: [(Slot, HotKey)] {
        var keys: [(Slot, HotKey?)] = [
            (.capture, preferences[Key.captureShortcut]), (.screen, preferences[Key.screenShortcut]),
            (.window, preferences[Key.windowShortcut]), (.lastArea, preferences[Key.repeatShortcut]),
            (.delayed, preferences[Key.delayedShortcut]), (.text, preferences[Key.textShortcut]),
            (.translate, preferences[Key.translateShortcut]), (.record, preferences[Key.recordShortcut]),
            (.replay, preferences[Key.replayShortcut]),
        ]
        if preferences[Key.replaceSystemShortcuts] {
            keys.append((.systemScreen, SystemShortcuts.screen))
            keys.append((.systemArea, SystemShortcuts.area))
            keys.append((.systemPanel, SystemShortcuts.panel))
        }
        return keys.compactMap { slot, key in key.flatMap { $0.isUsable ? (slot, $0) : nil } }
    }

    private func installHandler() {
        var pressed = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetEventDispatcherTarget(), { _, event, context in
            var id = EventHotKeyID()
            let status = GetEventParameter(
                event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil, MemoryLayout<EventHotKeyID>.size, nil, &id)
            guard status == noErr, id.signature == ShortcutCenter.signature, let slot = Slot(rawValue: id.id), let context else {
                return OSStatus(eventNotHandledErr)
            }
            // Carbon delivers on the main thread.
            let center = Unmanaged<ShortcutCenter>.fromOpaque(context).takeUnretainedValue()
            MainActor.assumeIsolated { center.onPress?(slot) }
            return noErr
        }, 1, &pressed, Unmanaged.passUnretained(self).toOpaque(), &handler)
    }
}
