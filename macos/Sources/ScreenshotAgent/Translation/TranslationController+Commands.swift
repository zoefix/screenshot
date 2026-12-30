import AppKit
import Export
import ScreenshotCore
import ScreenshotKit

/// What can be done with a translation as a whole.
extension TranslationController {
    func perform(_ command: TranslationCommand) {
        switch command {
        case .show(let mode): show(mode)
        case .copyPicture: copyPicture()
        case .copyText: copyText()
        case .save: deliver(.save)
        case .pin: pin()
        case .edit: compose { [outlets] content, order in outlets.edit(content, order) }
        case .languages: bar?.content.openLanguages()
        case .confirm: confirm()
        case .stepBack: stepBack()
        case .close: close()
        case .walk(let step): walk(step)
        case .move(let dx, let dy): move(dx: dx, dy: dy)
        }
    }

    func perform(_ action: TranslationAction) {
        switch action {
        case .download, .settings: openSettings()
        case .cover: translation.cover()
        case .stay: translation.stay()
        case .retry: translation.retry()
        }
    }

    private func confirm() {
        if isWalking, let focused { return openCard(of: focused) }
        if copyPicture() { close() }
    }

    /// The card first, then the original next to the translation, and then everything.
    private func stepBack() {
        if card != nil { return closeCard(keepsText: false) }
        // This is about leaving and not about what the user likes to see.
        if mode == .both { change(to: .translation) } else { close() }
    }

    private func move(dx: CGFloat, dy: CGFloat) {
        guard !coversDisplay else { return }
        panel.setFrameOrigin(CGPoint(x: panel.frame.minX + dx, y: panel.frame.minY - dy))
    }

    // MARK: Taking it along

    /// False when there is nothing yet.
    @discardableResult
    private func copyPicture() -> Bool { deliver(.copyPicture) }

    @discardableResult
    private func deliver(_ command: TranslationCommand) -> Bool {
        guard hasPicture else {
            NSSound.beep()
            return false
        }
        outlets.deliver(order(saves: command == .save), takeIsNew(), translation.composer())
        bar?.content.confirm(command)
        return true
    }

    private func copyText() {
        let text = translation.text
        guard !text.isEmpty else { return NSSound.beep() }
        copy(text)
        bar?.content.confirm(.copyText)
        Announcement.say(L("read.copied"))
    }

    func copy(_ text: String) {
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }

    /// The pinned picture takes the place of this one.
    private func pin() {
        compose { [outlets, place] content, order in
            var content = content
            content.origin = place.origin
            try outlets.pin(content, order)
        }
    }

    /// Goes on with the finished picture somewhere else. Until that is ready, everything stays as it is.
    private func compose(_ next: @escaping (ImageContent, ImageDelivery.Order) throws -> Void) {
        guard hasPicture else { return NSSound.beep() }
        let work = translation.composer(), order = order()
        Task {
            do {
                try next(try await work(), order)
                close(isAnimated: false)
            } catch {
                outlets.failed(error)
            }
        }
    }

    private var hasPicture: Bool { !translation.words.isEmpty }

    private func order(saves: Bool = false) -> ImageDelivery.Order {
        ImageDelivery.Order(
            style: details.style ?? preferences[Key.outputStyle], saves: saves, copies: !saves || preferences[Key.copyWhenSaving],
            kind: details.kind, appName: details.appName, bundleID: apps.first, apps: apps, place: place)
    }

    /// The history gets the same picture only once.
    private func takeIsNew() -> Bool {
        defer { keptEdition = translation.edition }
        return keptEdition != translation.edition
    }

    // MARK: Settings

    private func openSettings() {
        if case .notice = translation.status { isWaitingForSettings = true }
        // What lies on the whole display would lie on the settings as well.
        if coversDisplay { setLevel(.normal) }
        outlets.openSettings()
    }

    /// The user is back. If something was missing, it may be there by now.
    func returned() {
        if coversDisplay { setLevel(.statusBar) }
        guard isWaitingForSettings else { return }
        isWaitingForSettings = false
        if case .notice = translation.status { translation.start() }
    }

    private func setLevel(_ level: NSWindow.Level) {
        for window in [panel, bar] as [NSPanel?] where window?.level != level { window?.level = level }
    }

    // MARK: Menus

    func languageMenu() -> NSMenu {
        let menu = NSMenu(), target = translation.target
        menu.autoenablesItems = false
        let items = LanguageMenu.items(current: target, preferences) { [weak self] tag in
            if !isSameLanguage(one: tag, other: target) { self?.translation.translate(into: tag) }
        }
        items.forEach(menu.addItem)
        menu.addItem(.separator())
        if let source = translation.idleModel {
            menu.addItem(NSMenuItem(source.joined(L("translate.refine", source.title)), symbol: "wand.and.sparkles") { [weak self] in
                self?.translation.refineAfterAll()
            })
        }
        menu.addItem(NSMenuItem(L("translate.settings"), symbol: "gearshape") { [weak self] in self?.openSettings() })
        return menu
    }

    /// Everything there is to do: about what is in the way, with the block under the pointer, and with all of it.
    func menu(for id: Int?) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        for action in translation.status.actions {
            menu.addItem(NSMenuItem(action.name) { [weak self] in self?.perform(action) })
        }
        if !menu.items.isEmpty { menu.addItem(.separator()) }
        if let id { addItems(for: id, to: menu) }
        for mode in TranslationMode.allCases {
            add(mode.name, nil, "\(mode.rawValue)", [], .show(mode), isOn: mode == self.mode, to: menu)
        }
        menu.addItem(.separator())
        add(L("translate.copyPicture"), "photo.on.rectangle", "c", .command, .copyPicture, isEnabled: hasPicture, to: menu)
        add(L("translate.copyText"), "doc.on.doc", "c", [.command, .shift], .copyText, isEnabled: !translation.text.isEmpty, to: menu)
        add(L("action.save"), "square.and.arrow.down", "s", .command, .save, isEnabled: hasPicture, to: menu)
        add(L("selection.pin"), "pin", "p", [], .pin, isEnabled: hasPicture, to: menu)
        add(L("selection.edit"), "macwindow.and.cursorarrow", "e", [], .edit, isEnabled: hasPicture, to: menu)
        menu.addItem(.separator())
        let languages = NSMenuItem(title: L("translation.target"), action: nil, keyEquivalent: "")
        languages.image = NSImage(systemSymbolName: "translate", accessibilityDescription: nil)
        languages.submenu = languageMenu()
        menu.addItem(languages)
        menu.addItem(.separator())
        add(L("action.close"), "xmark", "w", .command, .close, to: menu)
        return menu
    }

    private func addItems(for id: Int, to menu: NSMenu) {
        guard let block = translation.block(id) else { return }
        let words = translation.words(for: block), isRestored = translation.restored.contains(id)
        menu.addItem(NSMenuItem(L("translate.card.open"), symbol: "character.cursor.ibeam") { [weak self] in self?.openCard(of: id) })
        menu.addItem(NSMenuItem(L("translate.card.copyTranslation"), symbol: "doc.on.doc") { [weak self] in
            self?.copy(words)
            Toast.show(L("read.copied"), symbol: "doc.on.doc")
        })
        menu.addItem(NSMenuItem(
            L("translate.card.original"), symbol: "eye", isOn: isRestored, isEnabled: translation.words[id] != nil
        ) { [weak self] in self?.translation.restore(id, !isRestored) })
        menu.addItem(.separator())
    }

    private func add(
        _ title: String, _ symbol: String?, _ key: String, _ modifiers: NSEvent.ModifierFlags, _ command: TranslationCommand, isOn: Bool = false,
        isEnabled: Bool = true, to menu: NSMenu
    ) {
        let item = NSMenuItem(title, symbol: symbol, isOn: isOn, isEnabled: isEnabled) { [weak self] in self?.perform(command) }
        item.keyEquivalent = key
        item.keyEquivalentModifierMask = modifiers
        menu.addItem(item)
    }
}
