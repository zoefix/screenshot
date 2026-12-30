import AppKit
import Observation
import ScreenshotKit

/// What the windows of Studio share.
@Observable
final class Studio {
    let preferences: PreferenceModel
    let captures: CaptureStore
    let reader: any TextReading
    @ObservationIgnored let pasteboard: NSPasteboard
    let navigation = SettingsNavigation()
    let recorder: ShortcutRecorder
    let updates: UpdateModel
    let models: ModelSetup
    let assistants: AssistantSetup
    let packs: LanguagePacks
    let onboarding: OnboardingModel
    /// Asks the resident app for something.
    let send: (AgentCommand) -> Void
    @ObservationIgnored var show: (StudioWindow) -> Void = { _ in }
    @ObservationIgnored var close: (StudioWindow) -> Void = { _ in }

    /// The texts on screen stay in the language Studio started with.
    private let startLanguage: AppLanguage

    init(
        preferences store: Preferences, service: any UpdateService, captures: CaptureStore = CaptureStore(),
        reader: any TextReading = ReaderProcess(), keys: any KeyDesk = KeyProcess(), look: any AssistantLooking = AssistantLook(),
        languages: any LanguagePackSource = SystemLanguagePacks(), pasteboard: NSPasteboard = .general,
        send: @escaping (AgentCommand) -> Void
    ) {
        let preferences = PreferenceModel(store: store)
        self.preferences = preferences
        self.captures = captures
        self.reader = reader
        self.pasteboard = pasteboard
        self.send = send
        recorder = ShortcutRecorder(preferences: preferences, send: send)
        updates = UpdateModel(preferences: preferences, service: service)
        models = ModelSetup(preferences: preferences, desk: keys)
        assistants = AssistantSetup(preferences: preferences, look: look)
        packs = LanguagePacks(source: languages)
        onboarding = OnboardingModel(preferences: preferences, send: send)
        startLanguage = preferences[Key.language]
    }

    var needsRelaunch: Bool { preferences[Key.language] != startLanguage }

    /// Starts the resident app and Studio again, so both use the language just chosen.
    func relaunch() {
        send(.relaunch)
        Task {
            let configuration = NSWorkspace.OpenConfiguration()
            configuration.createsNewApplicationInstance = true
            configuration.addsToRecentItems = false
            configuration.arguments = StudioLink.arguments(for: .settings(.general))
            do {
                let app = Bundle.main.bundleURL
                _ = try await NSWorkspace.shared.openApplication(at: app, configuration: configuration)
                // Not from within this task: the editors save before Studio quits, and that needs the main actor.
                NSApp.perform(#selector(NSApplication.terminate(_:)), with: nil, afterDelay: 0)
            } catch {
                Log.studio.error("Studio did not start again: \(error.localizedDescription, privacy: .public)")
            }
        }
    }
}
