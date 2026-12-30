import AppKit
import ScreenshotKit
import SwiftUI
@testable import StudioUI

/// Writes a picture of everything that the settings of the translation can show, without any service and any key.
final class TranslationSettingsCheck {
    /// All of the pane, which nobody sees without scrolling.
    private static let size = CGSize(width: SettingsView.size.width, height: 1080)

    private let preferences: Preferences
    private let studio: Studio
    private let save: (NSWindow, String) async throws -> Void

    init(_ preferences: Preferences, _ captures: CaptureStore, save: @escaping (NSWindow, String) async throws -> Void) {
        self.preferences = preferences
        self.save = save
        studio = Studio(
            preferences: preferences, service: UpdaterClient(), captures: captures, keys: ScriptedKeys(), look: ScriptedAssistants(),
            languages: ScriptedLanguages()
        ) { _ in }
    }

    func run(_ suffix: String) async throws {
        defer {
            preferences.reset(Key.translateEngine)
            preferences.reset(Key.model(of: .deepSeek))
            preferences.reset(Key.modelTemperature(of: .deepSeek))
            preferences.reset(Key.modelExtras(of: .deepSeek))
            preferences.reset(Key.assistant)
        }
        preferences[Key.glossary] = Glossary([.init(word: "Aurora"), .init(word: "workspace", translation: "工作區")])
        studio.navigation.show(.translation)
        preferences[Key.translateEngine] = .cloud
        preferences[Key.cloudService] = .kimi
        try await pane("t1-key\(suffix)")

        ModelConsent(preferences).add("api.deepseek.com")
        preferences[Key.cloudService] = .deepSeek
        try await pane("t2-ready\(suffix)") { [studio] in studio.models.test() }

        let setup = studio.models
        try await save(.dialog(equip(ModelBrowser(setup: setup) {}, studio), title: "", size: CGSize(width: ModelBrowser.width, height: 430)), "t4-models\(suffix)")
        setup.choose(ScriptedKeys.models[2])
        preferences[Key.modelTemperature(of: .deepSeek)] = 0.3
        preferences[Key.modelExtras(of: .deepSeek)] = #"{ "service_tier": "flex", "thinking": { "type": "auto" } }"#
        if let access = setup.access {
            let rows = Form { ModelRows(setup: setup, access: access, showsMore: true) }.formStyle(.grouped)
            try await save(.dialog(equip(rows, studio), title: "", size: CGSize(width: 560, height: 640)), "t3-more\(suffix)")
        }
        // Far below the first ones.
        setup.choose(ScriptedKeys.models[12])
        try await save(.dialog(equip(ModelBrowser(setup: setup) {}, studio), title: "", size: CGSize(width: ModelBrowser.width, height: 430)), "t7-chosen\(suffix)")

        preferences[Key.cloudService] = .custom
        try await pane("t5-custom\(suffix)")
        preferences[Key.translateEngine] = .assistant
        ModelConsent(preferences).add(Assistant.codex.consent)
        try await pane("t6-agent\(suffix)")
        // One that has nothing but what costs extra.
        preferences[Key.assistant] = .qwen
        try await pane("t9-paid\(suffix)")

        // The message has to stay for as long as nothing else happens.
        ModelConsent(preferences).add("api.openai.com")
        preferences[Key.translateEngine] = .cloud
        preferences[Key.cloudService] = .openAI
        try await pane("t8-refused\(suffix)", after: 1) {
            setup.key = "sk-of-somebody-else"
            setup.connect()
        }
        for host in ["api.deepseek.com", "api.openai.com"] { ModelConsent(preferences).remove(host) }
    }

    /// `act` happens when everything has been asked that is asked by itself, and the picture is taken so many seconds later than usual.
    private func pane(_ name: String, after seconds: Double = 0, _ act: @escaping () -> Void = {}) async throws {
        let window = NSWindow.settings(equip(SettingsView(), studio))
        window.setContentSize(Self.size)
        Task {
            try? await Task.sleep(for: .seconds(0.35))
            act()
        }
        // Nothing happens in a window that nobody has shown yet.
        window.level = Stage.level
        window.orderBack(nil)
        try await Task.sleep(for: .seconds(seconds))
        try await save(window, name)
    }
}

private nonisolated struct ScriptedKeys: KeyDesk {
    static let models = [
        ModelChoice(id: "deepseek-flash", name: "DeepSeek-V4.1-Flash", traits: ModelTraits(sees: true, efforts: [.off, .low, .high, .max])),
        ModelChoice(id: "deepseek-v4-pro", name: "DeepSeek-V4-Pro", traits: ModelTraits(sees: false, efforts: [.off, .low, .high, .max])),
        ModelChoice(id: "somebody/tuned-7b", traits: ModelTraits(sees: false, efforts: [], without: [.temperature, .extras])),
    ] + (1...12).map { ModelChoice(id: "deepseek-preview-\($0)", name: "DeepSeek Preview \($0)", traits: ModelTraits(sees: $0 % 2 == 0, efforts: $0 % 3 == 0 ? [] : [.low, .high])) }

    func ask(_ order: KeyOrder) async throws -> KeyAnswer {
        let isKept = order.access.service == .deepSeek
        guard order.action == .check else { return KeyAnswer(isKept: isKept) }
        guard order.access.service != .openAI else { return KeyAnswer(isKept: false, check: ModelCheck(problem: .badKey)) }
        let isTest = !order.access.model.isNone
        return KeyAnswer(
            isKept: isKept, check: isTest ? ModelCheck(traits: order.access.model.traits, seconds: 0.94) : ModelCheck(models: Self.models))
    }
}

private nonisolated struct ScriptedAssistants: AssistantLooking {
    func reports() -> AsyncStream<AssistantReport> {
        let codex = AssistantReport(
            .codex, models: [.init(id: "gpt-6-luna", name: "GPT-6-Luna", efforts: ["low", "medium", "high"], effort: "low")], usual: .init(model: "gpt-6-luna", effort: "low"))
        let reports = [
            codex, AssistantReport(.agy, trouble: .missing), AssistantReport(.dsh, trouble: .login),
            AssistantReport(.qwen, models: [.init(id: "openrouter.ai/qwen4-max", name: "qwen4-max", by: "openrouter.ai", paid: true)]),
        ]
        return AsyncStream { continuation in
            reports.forEach { continuation.yield($0) }
            continuation.finish()
        }
    }
}
