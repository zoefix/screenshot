import ScreenshotKit

/// The global shortcuts a user can set, in the order the settings show them.
nonisolated enum ShortcutSlot: String, CaseIterable, Identifiable, Sendable {
    case capture, window, screen, text, translate
    case lastArea = "repeat"
    case delayed, record, replay

    var id: Self { self }

    var key: PreferenceKey<HotKey?> {
        switch self {
        case .capture: Key.captureShortcut
        case .text: Key.textShortcut
        case .translate: Key.translateShortcut
        case .window: Key.windowShortcut
        case .screen: Key.screenShortcut
        case .lastArea: Key.repeatShortcut
        case .delayed: Key.delayedShortcut
        case .record: Key.recordShortcut
        case .replay: Key.replayShortcut
        }
    }

    var title: String { L("studio.shortcut.\(rawValue)") }
}

extension PreferenceModel {
    var hasDefaultShortcuts: Bool { ShortcutSlot.allCases.allSatisfy { self[$0.key] == $0.key.defaultValue } }

    func restoreDefaultShortcuts() {
        for slot in ShortcutSlot.allCases { reset(slot.key) }
    }
}
