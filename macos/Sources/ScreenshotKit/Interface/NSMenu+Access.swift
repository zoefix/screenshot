import AppKit

extension NSMenu {
    /// Everything that can be chosen in here, as actions of the thing that the menu belongs to. VoiceOver finds them there without
    /// opening it. A long list, such as that of all languages, is better looked for in the menu itself.
    @MainActor public var spokenActions: [NSAccessibilityCustomAction] { spokenActions(in: nil) }

    @MainActor
    private func spokenActions(in group: String?) -> [NSAccessibilityCustomAction] {
        items.flatMap { item -> [NSAccessibilityCustomAction] in
            guard item.isEnabled, !item.isHidden, !item.isSeparatorItem else { return [] }
            let name = [group, item.title].compactMap { $0 }.joined(separator: ": ")
            if let submenu = item.submenu { return submenu.items.count > 9 ? [] : submenu.spokenActions(in: name) }
            guard let action = item.action, let target = item.target else { return [] }
            return [NSAccessibilityCustomAction(name: name) { NSApplication.shared.sendAction(action, to: target, from: item) }]
        }
    }
}
