import AppKit
import ScreenshotKit
import SwiftUI

/// Opens every kind of window at most once, an editor for each capture, and lets go of it when it closes.
public final class StudioWindows: NSObject, NSWindowDelegate {
    private nonisolated enum Kind: Hashable {
        case settings, onboarding, update, history
        /// With the capture of this identifier.
        case editor(String)
        /// The one at this path.
        case movie(String)

        init(_ window: StudioWindow) {
            self = switch window {
            case .settings: .settings
            case .onboarding: .onboarding
            case .update: .update
            case .history: .history
            case .editor(let id): .editor(id)
            case .movie(let path): .movie(path)
            }
        }

        /// People work in these for a while, so Studio behaves like any other app meanwhile.
        var isWorkplace: Bool {
            switch self {
            case .history, .editor, .movie: true
            case .settings, .onboarding, .update: false
            }
        }
    }

    /// Told how many windows are open each time that changes. One that still has something to do counts as well.
    public var onCountChange: ((Int) -> Void)?

    private let studio: Studio
    private let presence = StudioPresence()
    private var windows: [Kind: NSWindow] = [:]
    /// The last changes of editors that have closed, on their way to the disk.
    private var saving: [Kind: Task<Void, Never>] = [:]
    /// Images that the history was still saving when it closed.
    private var finishing: [UUID: Task<Void, Never>] = [:]

    public init(preferences: Preferences = .shared, send: @escaping (AgentCommand) -> Void = { AgentLink.send($0) }) {
        studio = Studio(preferences: preferences, service: UpdaterClient(), send: send)
        super.init()
        studio.show = { [weak self] in self?.show($0) }
        studio.close = { [weak self] in self?.windows[Kind($0)]?.close() }
    }

    /// Whether Studio needs an icon in the Dock and a menu bar for this window.
    static func isWorkplace(_ window: StudioWindow) -> Bool { Kind(window).isWorkplace }

    public func show(_ window: StudioWindow) {
        let kind = Kind(window), isNew = windows[kind] == nil
        if let saving = saving[kind] {
            // The same capture again, before its last changes are on the disk.
            Task {
                await saving.value
                show(window)
            }
            return
        }
        prepare(for: window)
        guard let target = windows[kind] ?? open(kind) else { return missesCapture() }
        let frame = target.frame
        if kind.isWorkplace { presence.appear() }
        if target.isMiniaturized { target.deminiaturize(nil) }
        // The system hides an app that loses its icon in the Dock.
        if NSApp.isHidden { NSApp.unhide(nil) }
        NSApp.activate()
        target.makeKeyAndOrderFront(nil)
        // The system may refuse to activate an app the user did not click on. The window still belongs in front.
        if !NSApp.isActive { target.orderFrontRegardless() }
        guard isNew else { return }
        if kind == .settings { target.settleSettings(in: frame) }
        if target is EditorWindow || target is MovieWindow { target.settle(in: frame) }
    }

    private func prepare(for window: StudioWindow) {
        switch window {
        case .settings(let pane): studio.navigation.show(pane)
        case .onboarding: studio.onboarding.resume()
        case .update: studio.updates.prepareForWindow()
        case .history, .editor, .movie: break
        }
    }

    /// Nil when it is about a capture that is not there any more.
    private func open(_ kind: Kind) -> NSWindow? {
        guard let window = make(kind) else { return nil }
        window.delegate = self
        windows[kind] = window
        countChanged()
        return window
    }

    private func make(_ kind: Kind) -> NSWindow? {
        switch kind {
        case .settings:
            return NSWindow.settings(equip(SettingsView()))
        case .onboarding:
            let title = L("studio.onboarding.window")
            return NSWindow.dialog(equip(OnboardingView()), title: title, size: OnboardingView.size)
        case .update:
            return NSWindow.dialog(equip(UpdateView()), title: L("studio.updates.window"), size: UpdateView.size)
        case .history:
            let model = HistoryModel(studio)
            return HistoryWindow(model, equip(HistoryView(model: model)))
        case .editor(let id):
            let model = EditorModel(id, store: studio.captures, preferences: studio.preferences.store, reader: studio.reader, pasteboard: studio.pasteboard)
            guard let model else { return nil }
            let other = NSApp.orderedWindows.first { $0 is EditorWindow && $0.isVisible }
            return EditorWindow(model, equip(EditorView(model: model)), beside: other)
        case .movie(let path):
            let model = MovieModel(URL(filePath: path), preferences: studio.preferences.store)
            let other = NSApp.orderedWindows.first { $0 is MovieWindow && $0.isVisible }
            return MovieWindow(model, equip(MovieView(model: model)), beside: other)
        }
    }

    private func equip(_ content: some View) -> some View {
        content
            .environment(studio)
            .environment(\.locale, Locale(identifier: Localization.current))
    }

    /// Somebody has deleted the capture, or it was too old. The others are what comes closest.
    private func missesCapture() {
        show(.history)
        let history = windows[.history] as? HistoryWindow
        history?.model.notice = HistoryNotice(text: L("history.gone"), symbol: "questionmark.folder")
    }

    // MARK: Ending

    var isEmpty: Bool { windows.isEmpty }
    private func countChanged() { onCountChange?(windows.count + saving.count + finishing.count) }

    /// Whether there may be something that is not on the disk yet.
    var hasChanges: Bool {
        guard saving.isEmpty, finishing.isEmpty else { return true }
        return windows.values.contains { $0 is EditorWindow || ($0 as? HistoryWindow)?.model.isBusy == true }
    }

    /// Before Studio quits: whatever was drawn, typed or saved until now is on the disk afterwards.
    func saveChanges() async {
        for case let editor as EditorWindow in windows.values {
            editor.rememberFrame()
            editor.endTyping()
            await editor.model.save()
        }
        for case let history as HistoryWindow in windows.values { await history.model.finish() }
        for change in Array(saving.values) + Array(finishing.values) { await change.value }
    }

    /// Before Studio quits: nothing it started may stay behind.
    func endEverything() {
        studio.recorder.stop()
        studio.updates.cancel()
    }

    private func save(_ editor: EditorWindow, _ kind: Kind) {
        editor.rememberFrame()
        editor.endTyping()
        saving[kind] = Task {
            await editor.model.save()
            saving[kind] = nil
            countChanged()
        }
    }

    private func finish(_ model: HistoryModel) {
        guard model.isBusy else { return }
        let id = UUID()
        finishing[id] = Task {
            await model.finish()
            finishing[id] = nil
            countChanged()
        }
    }

    // MARK: NSWindowDelegate

    public func windowShouldClose(_ sender: NSWindow) -> Bool {
        sender !== windows[.update] || studio.updates.canBeInterrupted
    }

    public func windowWillClose(_ notification: Notification) {
        guard let window = notification.object as? NSWindow,
              let kind = windows.first(where: { $0.value === window })?.key else { return }
        studio.recorder.stop()
        switch kind {
        case .settings, .editor: if NSColorPanel.sharedColorPanelExists { NSColorPanel.shared.close() }
        case .update: studio.updates.cancel()
        case .onboarding, .history: break
        case .movie: (window as? MovieWindow)?.rememberFrame()
        }
        if let editor = window as? EditorWindow { save(editor, kind) }
        if let history = window as? HistoryWindow { finish(history.model) }
        windows[kind] = nil
        if kind.isWorkplace, !windows.keys.contains(where: \.isWorkplace) {
            presence.disappear { [weak self] in self.map { Array($0.windows.values) } ?? [] }
        }
        countChanged()
        // The tasks of the views end with their content, not with the window.
        DispatchQueue.main.async { window.contentViewController = nil }
    }

    // MARK: Commands of the menu bar

    @objc func showAbout(_ sender: Any?) { show(.settings(.about)) }
    @objc func showSettings(_ sender: Any?) { show(.settings(studio.navigation.pane)) }
    @objc func showHistory(_ sender: Any?) { show(.history) }

    /// Reached through the responder chain, which includes the delegate of the key window.
    @objc func find(_ sender: Any?) { studio.navigation.startSearching() }
}

extension StudioWindows: NSMenuItemValidation {
    public func validateMenuItem(_ item: NSMenuItem) -> Bool {
        guard item.action == #selector(find(_:)) else { return true }
        item.title = L("studio.menu.find")
        return windows[.settings]?.isKeyWindow == true
    }
}
