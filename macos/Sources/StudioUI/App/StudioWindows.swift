import AppKit
import ScreenshotKit
import SwiftUI

/// Opens every kind of window at most once and lets go of it when it closes.
public final class StudioWindows: NSObject, NSWindowDelegate {
    private nonisolated enum Kind { case settings, onboarding, update }

    /// Told how many windows are open each time that changes.
    public var onCountChange: ((Int) -> Void)?

    private let studio: Studio
    private var windows: [Kind: NSWindow] = [:]

    public init(preferences: Preferences = .shared, send: @escaping (AgentCommand) -> Void = { AgentLink.send($0) }) {
        studio = Studio(preferences: preferences, service: UpdaterClient(), send: send)
        super.init()
        studio.show = { [weak self] in self?.show($0) }
        studio.close = { [weak self] in self?.windows[Self.kind(of: $0)]?.close() }
    }

    public func show(_ window: StudioWindow) {
        let kind = Self.kind(of: window), isNew = windows[kind] == nil
        prepare(for: window)
        let target = windows[kind] ?? open(kind), frame = target.frame
        NSApp.activate()
        target.makeKeyAndOrderFront(nil)
        // The system may refuse to activate an app the user did not click on. The window still belongs in front.
        if !NSApp.isActive { target.orderFrontRegardless() }
        if isNew, kind == .settings { target.settleSettings(in: frame) }
    }

    /// Before Studio quits: nothing it started may stay behind.
    func endEverything() {
        studio.recorder.stop()
        studio.updates.cancel()
    }

    /// ⌘F. Reached through the responder chain, which includes the delegate of the key window.
    @objc func findSetting(_ sender: Any?) {
        if windows[.settings]?.isKeyWindow == true { studio.navigation.startSearching() }
    }

    private func prepare(for window: StudioWindow) {
        switch window {
        case .settings(let pane): studio.navigation.show(pane)
        case .onboarding: studio.onboarding.resume()
        case .update: studio.updates.prepareForWindow()
        }
    }

    private func open(_ kind: Kind) -> NSWindow {
        let window = switch kind {
        case .settings:
            NSWindow.settings(equip(SettingsView()))
        case .onboarding:
            NSWindow.dialog(equip(OnboardingView()), title: L("studio.onboarding.window"), size: OnboardingView.size)
        case .update:
            NSWindow.dialog(equip(UpdateView()), title: L("studio.updates.window"), size: UpdateView.size)
        }
        window.delegate = self
        windows[kind] = window
        onCountChange?(windows.count)
        return window
    }

    private func equip(_ content: some View) -> some View {
        content
            .environment(studio)
            .environment(\.locale, Locale(identifier: Localization.current))
    }

    private static func kind(of window: StudioWindow) -> Kind {
        switch window {
        case .settings: .settings
        case .onboarding: .onboarding
        case .update: .update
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
        case .settings: if NSColorPanel.sharedColorPanelExists { NSColorPanel.shared.close() }
        case .update: studio.updates.cancel()
        case .onboarding: break
        }
        windows[kind] = nil
        onCountChange?(windows.count)
        // The tasks of the views end with their content, not with the window.
        DispatchQueue.main.async { window.contentViewController = nil }
    }
}
