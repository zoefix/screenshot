import ScreenshotKit

/// Combinations that more than one function of the app would answer to.
nonisolated struct ShortcutConflicts: Equatable, Sendable {
    /// Something a combination can belong to.
    enum Owner: Hashable, Sendable {
        case slot(ShortcutSlot)
        /// ⇧⌘3, ⇧⌘4 and ⇧⌘5 while the app stands in for those of the system.
        case system

        var title: String {
            switch self {
            case .slot(let slot): slot.title
            case .system: L("studio.shortcuts.replace")
            }
        }
    }

    static let systemScreen = HotKey(keyCode: 20, modifiers: [.command, .shift])
    static let systemArea = HotKey(keyCode: 21, modifiers: [.command, .shift])
    static let systemPanel = HotKey(keyCode: 23, modifiers: [.command, .shift])

    private var owners: [HotKey: [Owner]] = [:]

    init(shortcuts: [ShortcutSlot: HotKey], replacesSystem: Bool) {
        for slot in ShortcutSlot.allCases {
            if let hotKey = shortcuts[slot] { owners[hotKey, default: []].append(.slot(slot)) }
        }
        guard replacesSystem else { return }
        for hotKey in [Self.systemScreen, Self.systemArea, Self.systemPanel] { owners[hotKey, default: []].append(.system) }
    }

    /// Who else answers to a combination of this owner.
    func others(than owner: Owner) -> [Owner] {
        let everyone: [Owner] = [.system] + ShortcutSlot.allCases.map(Owner.slot)
        return everyone.filter { other in
            other != owner && owners.values.contains { $0.contains(owner) && $0.contains(other) }
        }
    }
}

extension PreferenceModel {
    var shortcutConflicts: ShortcutConflicts {
        var shortcuts: [ShortcutSlot: HotKey] = [:]
        for slot in ShortcutSlot.allCases { shortcuts[slot] = self[slot.key] }
        return ShortcutConflicts(shortcuts: shortcuts, replacesSystem: self[Key.replaceSystemShortcuts])
    }
}
