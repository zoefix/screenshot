import AppKit
import Export
import ScreenshotKit

/// The icon in the menu bar and its menu, built each time it opens.
final class StatusMenu: NSObject, NSMenuDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let menu = NSMenu()
    private let preferences: Preferences
    private let captures: CaptureController
    private let recorder: RecordController
    private let replay: ReplayController
    private let pins: PinBoard
    private let updates: UpdateWatcher
    private let history: HistoryKeeper
    private let opener: ImageOpener

    init(
        preferences: Preferences, captures: CaptureController, recorder: RecordController, replay: ReplayController, pins: PinBoard,
        updates: UpdateWatcher, history: HistoryKeeper, opener: ImageOpener
    ) {
        self.preferences = preferences
        self.captures = captures
        self.recorder = recorder
        self.replay = replay
        self.pins = pins
        self.updates = updates
        self.history = history
        self.opener = opener
        super.init()
        menu.delegate = self
        menu.autoenablesItems = false
        item.menu = menu
        item.button?.toolTip = AppIdentity.name
        item.button?.target = self
        item.button?.action = #selector(clickedWhileRecording)
        item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        item.button?.imagePosition = .imageLeading
        refreshIcon()
    }

    // MARK: While something is recorded

    /// The icon becomes a clock. A click on it ends the recording, and the other mouse button opens the menu.
    func showRecording() {
        guard recorder.isRunning else {
            guard item.menu == nil else { return }
            item.menu = menu
            item.length = NSStatusItem.squareLength
            item.button?.title = ""
            return refreshIcon()
        }
        if item.menu != nil {
            item.menu = nil
            item.length = NSStatusItem.variableLength
        }
        let isPaused = recorder.phase == .running(isPaused: true)
        let image = NSImage(systemSymbolName: isPaused ? "pause.circle.fill" : "stop.circle.fill", accessibilityDescription: L("record.stop"))?
            .withSymbolConfiguration(.init(paletteColors: [.white, .systemRed]))
        image?.isTemplate = false
        item.button?.image = image
        item.button?.attributedTitle = NSAttributedString(
            string: " " + RecordBar.text(recorder.seconds), attributes: [.font: NSFont.monospacedDigitSystemFont(ofSize: 0, weight: .medium)])
    }

    @objc private func clickedWhileRecording(_ sender: NSStatusBarButton) {
        guard item.menu == nil else { return }
        // With the keyboard there is no other click, so that opens the menu, which begins with the end of the recording.
        let event = NSApp.currentEvent, isClick = event?.type == .leftMouseUp && event?.modifierFlags.contains(.control) == false
        guard !isClick else { return recorder.stop() }
        menu.popUp(positioning: nil, at: CGPoint(x: 0, y: sender.bounds.maxY + 6), in: sender)
    }

    private func addRecording(to menu: NSMenu) {
        guard case .running(let isPaused) = recorder.phase else {
            add(L("menu.record"), "record.circle", to: menu, #selector(record), preferences[Key.recordShortcut])
            if recorder.canDraw { addDrawing(to: menu) }
            return addReplay(to: menu)
        }
        add(L("record.stop"), "stop.circle", to: menu, #selector(stopRecording), preferences[Key.recordShortcut])
        add(L(isPaused ? "record.resume" : "record.pause"), isPaused ? "play" : "pause", to: menu, #selector(pauseRecording))
        addDrawing(to: menu)
        add(L("record.restart"), "arrow.counterclockwise", to: menu, #selector(restartRecording))
        add(L("record.discard"), "trash", to: menu, #selector(discardRecording))
        menu.addItem(.separator())
    }

    private func addDrawing(to menu: NSMenu) {
        menu.addItem(NSMenuItem(L("record.draw"), symbol: "pencil.tip", isOn: recorder.isDrawing) { [recorder] in recorder.perform(.draw) })
    }

    private func addReplay(to menu: NSMenu) {
        menu.addItem(NSMenuItem(L("replay"), symbol: "gobackward", isOn: preferences[Key.replay]) { [replay] in replay.toggle() })
        guard preferences[Key.replay] else { return }
        let title = L("replay.save", preferences[Key.replaySeconds])
        add(title, "square.and.arrow.down", to: menu, #selector(saveReplay), preferences[Key.replayShortcut], isEnabled: replay.canSave)
    }

    @objc private func record() { if !recorder.toggle() { captures.start(.recording) } }
    @objc private func saveReplay() { replay.save() }
    @objc private func stopRecording() { recorder.stop() }
    @objc private func pauseRecording() { recorder.perform(.pause) }
    @objc private func restartRecording() { recorder.perform(.restart) }
    @objc private func discardRecording() { recorder.perform(.discard) }

    /// A dot tells about an update.
    func refreshIcon() {
        let name = updates.available == nil ? "viewfinder" : "viewfinder.circle.badge.plus"
        let label = updates.available.map { AppIdentity.name + ", " + L("menu.update", $0.version) } ?? AppIdentity.name
        let image = NSImage(systemSymbolName: name, accessibilityDescription: label) ?? NSImage(systemSymbolName: "viewfinder", accessibilityDescription: label)
        image?.isTemplate = true
        item.button?.image = image
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if let release = updates.available {
            add(L("menu.update", release.version), "arrow.down.circle", to: menu, #selector(showUpdate))
            menu.addItem(.separator())
        }
        if recorder.isRunning { addRecording(to: menu) }
        add(L("menu.capture"), "viewfinder", to: menu, #selector(captureArea), preferences[Key.captureShortcut])
        add(L("menu.window"), "macwindow", to: menu, #selector(captureWindow), preferences[Key.windowShortcut])
        add(L("menu.screen"), "display", to: menu, #selector(captureScreen), preferences[Key.screenShortcut])
        add(L("menu.repeat"), "arrow.trianglehead.clockwise", to: menu, #selector(captureLastArea), preferences[Key.repeatShortcut], isEnabled: captures.hasLastArea)
        let delayed = NSMenuItem(title: L("menu.delayed"), action: nil, keyEquivalent: "")
        delayed.image = symbol("timer")
        delayed.submenu = delayMenu()
        menu.addItem(delayed)
        menu.addItem(.separator())
        add(L("menu.text"), "text.viewfinder", to: menu, #selector(captureText), preferences[Key.textShortcut])
        add(L("selection.translate"), "translate", to: menu, #selector(captureTranslation), preferences[Key.translateShortcut])
        if !recorder.isRunning { addRecording(to: menu) }
        let hasPins = pins.count > 0, hasWindows = !FloatingWindows.all.isEmpty
        if hasPins || hasWindows { menu.addItem(.separator()) }
        if hasWindows { add(FloatingWindows.title, "macwindow.on.rectangle", to: menu, #selector(focusWindow)) }
        if hasPins {
            add(L(pins.hasHidden ? "menu.pins.show" : "menu.pins.hide"), pins.hasHidden ? "eye" : "eye.slash", to: menu, #selector(togglePins))
            add(L("pin.closeAll"), "xmark.square", to: menu, #selector(closePins))
        }
        menu.addItem(.separator())
        let clipboard = NSMenuItem(title: L("menu.clipboard"), action: nil, keyEquivalent: "")
        clipboard.image = symbol("clipboard")
        clipboard.submenu = clipboardMenu()
        clipboard.isEnabled = opener.hasClipboardImage
        menu.addItem(clipboard)
        let recent = NSMenuItem(title: L("menu.recent"), action: nil, keyEquivalent: "")
        recent.image = symbol("clock.arrow.trianglehead.counterclockwise.rotate.90")
        recent.submenu = recentMenu()
        recent.isEnabled = recent.submenu?.items.isEmpty == false
        menu.addItem(recent)
        add(L("menu.history"), "photo.stack", to: menu, #selector(showHistory))
        add(L("menu.folder"), "folder", to: menu, #selector(openFolder))
        menu.addItem(.separator())
        add(L("menu.settings"), "gearshape", to: menu, #selector(showSettings), HotKey(keyCode: 43, modifiers: .command))
        add(L("menu.quit"), "xmark.rectangle", to: menu, #selector(quit), HotKey(keyCode: 12, modifiers: .command))
    }

    private func delayMenu() -> NSMenu {
        let menu = NSMenu(), chosen = preferences[Key.captureDelay]
        menu.autoenablesItems = false
        for seconds in [3, 5, 10] {
            let entry = NSMenuItem(title: L("menu.delayed.seconds", seconds), action: #selector(captureDelayed), keyEquivalent: "")
            entry.target = self
            entry.tag = seconds
            if seconds == chosen, let key = preferences[Key.delayedShortcut] { show(key, on: entry) }
            menu.addItem(entry)
        }
        return menu
    }

    private func clipboardMenu() -> NSMenu {
        let menu = NSMenu()
        for (title, symbol, purpose) in [
            ("selection.edit", "slider.horizontal.below.rectangle", ImageOpener.Purpose.edit), ("menu.text", "text.viewfinder", .read),
            ("selection.translate", "translate", .translate), ("selection.pin", "pin", .pin),
        ] {
            menu.addItem(NSMenuItem(L(title), symbol: symbol) { [opener] in opener.openClipboard(for: purpose) })
        }
        return menu
    }

    private func recentMenu() -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        for entry in history.recent(8) {
            let time = entry.date.formatted(date: Calendar.current.isDateInToday(entry.date) ? .omitted : .abbreviated, time: .shortened)
            let item = NSMenuItem(title: [entry.appName, time].compactMap { $0 }.joined(separator: " · "), action: #selector(openRecent), keyEquivalent: "")
            item.target = self
            item.representedObject = entry.id
            menu.addItem(item)
        }
        return menu
    }

    private func add(_ title: String, _ symbolName: String, to menu: NSMenu, _ action: Selector, _ key: HotKey? = nil, isEnabled: Bool = true) {
        let entry = NSMenuItem(title: title, action: action, keyEquivalent: "")
        entry.target = self
        entry.isEnabled = isEnabled
        entry.image = symbol(symbolName)
        if let key { show(key, on: entry) }
        menu.addItem(entry)
    }

    private func symbol(_ name: String) -> NSImage? { NSImage(systemSymbolName: name, accessibilityDescription: nil) }

    private func show(_ key: HotKey, on entry: NSMenuItem) {
        guard let character = key.displayParts.last, character.count == 1 else { return }
        entry.keyEquivalent = character.lowercased()
        var flags = NSEvent.ModifierFlags()
        if key.modifiers.contains(.command) { flags.insert(.command) }
        if key.modifiers.contains(.shift) { flags.insert(.shift) }
        if key.modifiers.contains(.option) { flags.insert(.option) }
        if key.modifiers.contains(.control) { flags.insert(.control) }
        entry.keyEquivalentModifierMask = flags
    }

    @objc private func captureArea() { captures.start(.area) }
    @objc private func captureWindow() { captures.start(.window) }
    @objc private func captureScreen() { captures.start(.screen) }
    @objc private func captureLastArea() { captures.start(.lastArea) }
    @objc private func captureText() { captures.start(.text) }
    @objc private func captureTranslation() { captures.start(.translation) }
    @objc private func captureDelayed(_ sender: NSMenuItem) { captures.start(.area, after: sender.tag) }
    @objc private func focusWindow() { FloatingWindows.focusNext() }
    @objc private func togglePins() { pins.setHidden(!pins.hasHidden) }
    @objc private func closePins() { pins.closeAll() }
    @objc private func openRecent(_ sender: NSMenuItem) { if let id = sender.representedObject as? String { StudioLink.show(.editor(id)) } }
    @objc private func showHistory() { StudioLink.show(.history) }
    @objc private func showSettings() { StudioLink.show(.settings(.general)) }
    @objc private func showUpdate() { StudioLink.show(.update) }
    @objc private func quit() { NSApp.terminate(nil) }

    @objc private func openFolder() {
        let folder = FileSaver(preferences).folder
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        NSWorkspace.shared.open(folder)
    }
}
