import AppKit
import ScreenshotKit

/// What can be done with the captures that are selected, for the grid as well as for the large picture.
enum HistoryMenu {
    static func make(for model: HistoryModel) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        func add(_ actions: HistoryAction..., to menu: NSMenu) {
            for action in actions {
                let isEnabled = model.canPerform(action)
                menu.addItem(NSMenuItem(action.title, symbol: action.symbol, isEnabled: isEnabled) { model.perform(action) })
            }
        }
        if model.viewer.entry == nil { add(.preview, to: menu) }
        add(.edit, to: menu)
        menu.addItem(.separator())
        add(.copy, .read, .translate, .save, to: menu)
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
