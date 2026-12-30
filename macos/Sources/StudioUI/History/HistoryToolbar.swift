import AppKit
import ScreenshotKit

/// The toolbar of the history. Above all captures it finds some of them, and above a single one it offers what can be
/// done with that one.
final class HistoryToolbar: NSObject {
    let toolbar = NSToolbar(identifier: "History")

    private let model: HistoryModel
    private let back = NSToolbarItem(itemIdentifier: NSToolbarItem.Identifier("back"))
    private let filter = NSMenuToolbarItem(itemIdentifier: NSToolbarItem.Identifier("filter"))
    private let search = NSSearchToolbarItem(itemIdentifier: NSToolbarItem.Identifier("search"))
    private var actions: [NSToolbarItem] = []

    init(_ model: HistoryModel) {
        self.model = model
        super.init()
        equip(back, L("history.back"), "chevron.backward", key: "esc", #selector(goBack))
        back.isNavigational = true
        actions = [HistoryAction.delete, .edit, .save, .read, .translate, .copy].map { action in
            let item = NSToolbarItem(itemIdentifier: NSToolbarItem.Identifier(action.rawValue))
            equip(item, action.title, action.symbol, key: action.key, #selector(press))
            if action == .copy { item.style = .prominent }
            return item
        }
        equip(filter, L("history.filter"), "line.3.horizontal.decrease", nil)
        filter.showsIndicator = false
        filter.menu = NSMenu()
        filter.menu.delegate = self
        search.toolTip = hint(L("history.find"), "⌘F")
        search.preferredWidthForSearchField = 230
        search.searchField.placeholderString = L("studio.search.prompt")
        search.searchField.delegate = self
        toolbar.delegate = self
        toolbar.displayMode = .iconOnly
        toolbar.allowsUserCustomization = false
        toolbar.allowsDisplayModeCustomization = false
        update()
    }

    /// A name, and the key that does the same.
    private func hint(_ name: String, _ key: String?) -> String { key.map { "\(name) (\($0))" } ?? name }

    private func equip(_ item: NSToolbarItem, _ name: String, _ symbol: String, key: String? = nil, _ action: Selector?) {
        item.label = name
        item.toolTip = hint(name, key)
        item.image = NSImage(systemSymbolName: symbol, accessibilityDescription: name)
        item.isBordered = true
        item.autovalidates = false
        guard let action else { return }
        item.target = self
        item.action = action
    }

    /// Whatever is read here calls for another update when it changes.
    func update() {
        let isViewing = model.viewer.entry != nil, wanted = model.filter
        for item in [back] + actions { item.isHidden = !isViewing }
        let isLit = model.viewer.text.isLit, read = actions.first { $0.itemIdentifier.rawValue == HistoryAction.read.rawValue }
        read?.backgroundTintColor = isLit ? .controlAccentColor : nil
        read?.label = isLit ? L("access.on", HistoryAction.read.title) : HistoryAction.read.title
        search.isHidden = isViewing
        filter.isHidden = isViewing
        filter.style = wanted.app == nil ? .plain : .prominent
        // Nothing but its color would say that it is in use.
        filter.label = wanted.app.map { L("history.filter") + ": " + $0 } ?? L("history.filter")
        filter.toolTip = filter.label
        // Not while somebody is typing: what is in the field is newer then.
        let field = search.searchField
        if field.currentEditor() == nil, field.stringValue != wanted.query { field.stringValue = wanted.query }
    }

    func beginSearching() {
        model.endViewing()
        search.isHidden = false
        search.beginSearchInteraction()
    }

    @objc private func goBack() { model.endViewing() }

    @objc private func press(_ item: NSToolbarItem) {
        if let action = HistoryAction(rawValue: item.itemIdentifier.rawValue) { model.perform(action) }
    }
}

extension HistoryToolbar: NSToolbarDelegate {
    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        [back.itemIdentifier, .flexibleSpace] + (actions + [filter, search]).map(\.itemIdentifier)
    }

    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        toolbarDefaultItemIdentifiers(toolbar)
    }

    func toolbar(
        _ toolbar: NSToolbar, itemForItemIdentifier identifier: NSToolbarItem.Identifier,
        willBeInsertedIntoToolbar isInserted: Bool
    ) -> NSToolbarItem? {
        ([back, filter, search] + actions).first { $0.itemIdentifier == identifier }
    }
}

// MARK: Looking for something

extension HistoryToolbar: NSSearchFieldDelegate {
    func controlTextDidChange(_ notification: Notification) {
        let field = search.searchField
        // Halfway through a character of an input method, nothing would be found.
        if let editor = field.currentEditor() as? NSTextView, editor.hasMarkedText() { return }
        model.filter.query = field.stringValue
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy selector: Selector) -> Bool {
        switch selector {
        case #selector(NSResponder.insertNewline(_:)), #selector(NSResponder.moveDown(_:)):
            model.enterGrid()
            return true
        case #selector(NSResponder.cancelOperation(_:)):
            if textView.string.isEmpty {
                model.enterGrid()
            } else {
                search.searchField.stringValue = ""
                model.filter.query = ""
            }
            return true
        default:
            return false
        }
    }
}

extension HistoryToolbar: NSMenuDelegate {
    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        add(L("history.filter.all"), nil, to: menu)
        if !model.apps.isEmpty { menu.addItem(.separator()) }
        for app in model.apps { add(app, app, to: menu) }
    }

    private func add(_ title: String, _ app: String?, to menu: NSMenu) {
        let item = NSMenuItem(title: title, action: #selector(choose), keyEquivalent: "")
        item.target = self
        item.representedObject = app
        item.state = model.filter.app == app ? .on : .off
        menu.addItem(item)
    }

    @objc private func choose(_ item: NSMenuItem) { model.filter.app = item.representedObject as? String }
}
