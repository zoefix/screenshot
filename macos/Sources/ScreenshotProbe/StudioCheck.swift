import AppKit
import ScreenshotKit
import SwiftUI
@testable import StudioUI

/// Writes a picture of every pane of the settings, every step of the onboarding and every state of an update.
final class StudioCheck {
    private let folder: URL
    private let preferences: Preferences
    private let service = ScriptedUpdates()
    /// Empty: the captures of whoever runs this are none of its business.
    private let captures = CaptureStore(
        root: FileManager.default.temporaryDirectory.appending(path: "screenshot-probe-studio-\(getpid())", directoryHint: .isDirectory))

    init(folder: URL) {
        self.folder = folder
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
    }

    /// `isQuick` leaves out everything but the settings of the translation.
    func run(isQuick: Bool = false) async throws {
        defer { try? FileManager.default.removeItem(at: captures.root) }
        for look in [NSAppearance.Name.aqua, .darkAqua] {
            NSApp.appearance = NSAppearance(named: look)
            let suffix = look == .aqua ? "" : "-dark"
            try await TranslationSettingsCheck(preferences, captures) { [self] in try await save($0, $1) }.run(suffix)
            if isQuick { continue }
            try await settings(suffix)
            try await onboarding(suffix)
            try await updates(suffix)
            let studio = Studio(preferences: preferences, service: service, captures: captures) { _ in }
            try await MovieCheck(studio) { [self] in try await save($0, $1) }.run(suffix)
        }
    }

    private func settings(_ suffix: String) async throws {
        let studio = Studio(preferences: preferences, service: service, captures: captures, languages: ScriptedLanguages()) { _ in }
        preferences[Key.screenPermission] = true
        preferences[Key.glossary] = Glossary([.init(word: "Aurora"), .init(word: "workspace", translation: "工作區")])
        for (index, pane) in SettingsPane.allCases.enumerated() {
            studio.navigation.show(pane)
            let window = NSWindow.settings(equip(SettingsView(), studio))
            window.setContentSize(SettingsView.size)
            try await save(window, "s\(index + 1)-\(pane.rawValue)\(suffix)")
        }
        preferences[Key.outputStyle] = .backdrop
        studio.navigation.show(.style)
        try await save(NSWindow.settings(equip(SettingsView(), studio)), "s7-style-backdrop\(suffix)")
        try await everyRow(studio, suffix)
        preferences.reset(Key.outputStyle)
    }

    /// The longest panes with everything switched on, in windows that show all of it.
    private func everyRow(_ studio: Studio, _ suffix: String) async throws {
        func picture(_ pane: SettingsPane, _ height: CGFloat, _ name: String) async throws {
            studio.navigation.show(pane)
            let window = NSWindow.settings(equip(SettingsView(), studio))
            window.contentMinSize = .zero
            window.setContentSize(CGSize(width: SettingsView.size.width, height: height))
            try await save(window, name + suffix)
        }
        preferences[Key.watermark] = "aurora.example"
        preferences[Key.outputRatio] = .wide
        try await picture(.style, 1240, "s7-style-all")
        preferences[Key.brightCaptures] = true
        preferences[Key.scrollsItself] = true
        preferences[Key.scrollPermission] = .denied
        try await picture(.capture, 1100, "s3-capture-all")
        try await picture(.shortcuts, 1240, "s2-shortcuts-all")
        preferences.reset(Key.watermark)
        preferences.reset(Key.outputRatio)
        preferences.reset(Key.brightCaptures)
        preferences.reset(Key.scrollsItself)
        preferences.reset(Key.scrollPermission)
    }

    private func onboarding(_ suffix: String) async throws {
        preferences[Key.screenPermission] = false
        let studio = Studio(preferences: preferences, service: service, captures: captures) { _ in }
        func picture(_ name: String) async throws {
            let window = NSWindow.dialog(equip(OnboardingView(), studio), title: "", size: OnboardingView.size)
            try await save(window, name + suffix)
        }
        try await picture("o1-permission")
        preferences[Key.screenPermission] = true
        studio.onboarding.resume()
        try await picture("o2-shortcuts")
        studio.onboarding.advance()
        try await picture("o3-practice")
        preferences[Key.practiceCaptures] += 1
        try await picture("o4-done")
    }

    private func updates(_ suffix: String) async throws {
        for (name, checks, installation) in ScriptedUpdates.stories {
            let service = ScriptedUpdates(checks: checks, installation: installation)
            let studio = Studio(preferences: preferences, service: service, captures: captures) { _ in }
            studio.updates.prepareForWindow()
            try await Task.sleep(for: .seconds(0.1))
            if !installation.isEmpty { studio.updates.install() }
            let window = NSWindow.dialog(equip(UpdateView(), studio), title: "", size: UpdateView.size)
            try await save(window, "u-\(name)\(suffix)")
            studio.updates.cancel()
            preferences.reset(Key.availableUpdate)
        }
    }

    private func save(_ window: NSWindow, _ name: String) async throws {
        window.level = Stage.level
        window.orderBack(nil)
        try await Task.sleep(for: .seconds(0.7))
        try await WindowPicture.save(window, to: folder.appending(path: name + ".png"))
        window.contentViewController = nil
        window.close()
    }
}

/// Everything that a view gets in the app, as if its window were the one in front.
func equip(_ content: some View, _ studio: Studio) -> some View {
    content.environment(studio).environment(\.locale, Localization.locale).environment(\.controlActiveState, .key)
}

private nonisolated struct ScriptedUpdates: UpdateService {
    var checks: [UpdateEvent] = []
    var installation: [UpdateEvent] = []

    static var stories: [(String, [UpdateEvent], [UpdateEvent])] {
        let release = ReleaseInfo(
            version: "1.4.0", title: "Screenshot 1.4.0",
            notes: """
                ## New
                - Capture a **scrolling page** as one long image.
                - Blur names and numbers with one stroke.

                ## Better
                - Selecting starts faster on displays with 5K and more.
                - The loupe shows colors as `OKLCH`.
                """,
            page: AppIdentity.repositoryURL.appending(path: "releases/tag/v1.4.0"), publishedAt: Date(timeIntervalSince1970: 1_798_000_000),
            archive: AppIdentity.repositoryURL, archiveSize: 8_214_000, checksums: AppIdentity.repositoryURL)
        return [
            ("current", [.upToDate], []), ("available", [.available(release)], []),
            ("downloading", [.available(release)], [.downloading(fraction: 0.62)]),
            ("failed", [.available(release)], [.failed(.offline, detail: "The Internet connection appears to be offline.")]),
        ]
    }

    func check() -> AsyncStream<UpdateEvent> { stream(checks, ends: true) }
    func install(_ release: ReleaseInfo) -> AsyncStream<UpdateEvent> { stream(installation, ends: false) }

    private func stream(_ events: [UpdateEvent], ends: Bool) -> AsyncStream<UpdateEvent> {
        AsyncStream { continuation in
            for event in events { continuation.yield(event) }
            if ends { continuation.finish() }
        }
    }
}

nonisolated struct ScriptedLanguages: LanguagePackSource {
    func packs(into target: String) async -> [LanguagePack] {
        let tags = ["en", "ja", "ko", "zh-Hant", "de", "es", "fr", "it", "pt-BR"].filter { $0 != target }
        return tags.map { LanguagePack(id: $0, state: ["en", "ja"].contains($0) ? .installed : .missing) }
    }
}
