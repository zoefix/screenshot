import AppKit

/// What can be done with the captures that are selected, for the grid as well as for the large picture.
enum HistoryMenu {
    static func make(for model: HistoryModel) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        func add(_ actions: HistoryAction..., to menu: NSMenu) {
            for action in actions { menu.addItem(HistoryMenuItem(action, model)) }
        }
        if model.viewer.entry == nil { add(.preview, to: menu) }
        add(.edit, to: menu)
        menu.addItem(.separator())
        add(.copy, .save, to: menu)
        menu.addItem(.separator())
        add(.reveal, to: menu)
        if model.canPerform(.stack) {
            let ways = NSMenu(), combine = NSMenuItem(title: L("history.combine"), action: nil, keyEquivalent: "")
            ways.autoenablesItems = false
            add(.stack, .line, to: ways)
            combine.image = NSImage(systemSymbolName: "rectangle.stack", accessibilityDescription: nil)
            combine.submenu = ways
            menu.addItem(combine)
        }
        menu.addItem(.separator())
        add(.delete, to: menu)
        return menu
    }
}

private final class HistoryMenuItem: NSMenuItem {
    private let kind: HistoryAction
    private let model: HistoryModel

    init(_ kind: HistoryAction, _ model: HistoryModel) {
        self.kind = kind
        self.model = model
        super.init(title: kind.title, action: #selector(choose), keyEquivalent: "")
        target = self
        image = NSImage(systemSymbolName: kind.symbol, accessibilityDescription: nil)
        isEnabled = model.canPerform(kind)
    }

    @available(*, unavailable) required init(coder: NSCoder) { fatalError() }

    @objc private func choose() { model.perform(kind) }
}
