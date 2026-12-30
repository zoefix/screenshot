import CoreGraphics
import Export
import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
import Testing
@testable import ScreenshotAgent

/// Keys in memory: tests never touch the keychain.
private nonisolated final class Pocket: KeyKeeping {
    private let keys: Mutex<[String: String]>

    init(_ keys: [String: String] = [:]) { self.keys = Mutex(keys) }

    var all: [String: String] { keys.withLock { $0 } }
    func key(for access: ModelAccess) -> String? { keys.withLock { $0[access.place ?? ""] } }
    func hasKey(for access: ModelAccess) -> Bool { key(for: access) != nil }
    func keep(_ key: String, for access: ModelAccess) -> Bool {
        guard let place = access.place, !key.isEmpty else { return false }
        keys.withLock { $0[place] = key }
        return true
    }
    func forget(_ access: ModelAccess) -> Bool {
        keys.withLock { $0[access.place ?? ""] = nil }
        return true
    }
}

struct ModelKeysTests {
    private let access = ModelAccess(.openAI, .responses, endpoint: "https://api.openai.com/v1", model: ModelChoice(id: "m"))

    private func answer(_ action: KeyOrder.Action, _ access: ModelAccess, _ pocket: Pocket) async -> (KeyAnswer, [ModelAccess]) {
        let asked = Mutex<[ModelAccess]>([])
        let answer = await KeyMode.answer(KeyOrder(action, access), keys: pocket) { access in
            asked.withLock { $0.append(access) }
            return ModelCheck()
        }
        return (answer, asked.withLock { $0 })
    }

    @Test func aKeyOnlyGoesToItsOwnAddress() async {
        let pocket = Pocket(["api.openai.com": "sk-1"])
        let (own, asked) = await answer(.check, access, pocket)
        #expect(own == KeyAnswer(isKept: true, check: ModelCheck()) && asked.map(\.key) == ["sk-1"])
        for endpoint in ["https://evil.example/v1", "https://api.openai.com.evil.example/v1", "https://api.openai.com:8443/v1", "https://api.openai.com@evil.example/v1"] {
            var other = access
            other.endpoint = endpoint
            let (answer, asked) = await answer(.check, other, pocket)
            #expect(answer == KeyAnswer(isKept: false, check: ModelCheck(problem: .noKey)) && asked.isEmpty, "\(endpoint)")
        }
    }

    @Test func aNewKeyIsTriedBeforeItIsKept() async {
        let pocket = Pocket()
        var new = access
        new.key = "sk-2"
        let (tried, asked) = await answer(.check, new, pocket)
        #expect(tried == KeyAnswer(isKept: false, check: ModelCheck()) && asked.map(\.key) == ["sk-2"] && pocket.all.isEmpty)
        let (kept, _) = await answer(.keep, new, pocket)
        #expect(kept == KeyAnswer(isKept: true) && pocket.all == ["api.openai.com": "sk-2"])
        let (gone, _) = await answer(.forget, access, pocket)
        #expect(gone == KeyAnswer(isKept: false) && pocket.all.isEmpty)
    }

    @Test func aKeyNeverComesBack() async throws {
        let (answer, _) = await answer(.look, access, Pocket(["api.openai.com": "sk-1"]))
        #expect(answer.isKept)
        #expect(!String(decoding: try JSONEncoder().encode(answer), as: UTF8.self).contains("sk-1"))
    }

    // MARK: Planning

    private func plan(_ pocket: Pocket, app: String? = "com.apple.Safari", _ set: (Preferences) -> Void) throws -> TranslationPlan {
        let suite = "screenshot-planner-\(UUID().uuidString)", preferences = Preferences(suite: suite)
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        set(preferences)
        let picture = try #require(Bitmap(width: 40, height: 30, colorSpace: CGColorSpaceCreateDeviceRGB()))
        let content = ImageContent(
            picture: picture, region: PixelRect(x: 4, y: 2, width: 30, height: 20), scale: 2, origin: .zero, display: 1)
        return TranslationPlanner(preferences: preferences, keys: pocket).plan(for: content, app: app)
    }

    private func cloud(_ preferences: Preferences) {
        preferences[Key.translateTarget] = "ja"
        preferences[Key.translateEngine] = .cloud
        preferences[Key.model(of: .openAI)] = ModelChoice(id: "m")
        ModelConsent(preferences).add("api.openai.com")
    }

    @Test func everythingStaysHereUnlessTheUserWantsAModel() throws {
        let plan = try plan(Pocket(["api.openai.com": "sk-1"])) { $0[Key.translateTarget] = "ja" }
        #expect(plan.model == .unwanted && plan.job.model == nil)
        #expect(plan.job.region == CGRect(x: 4, y: 2, width: 30, height: 20) && plan.job.scale == 2 && plan.job.target == "ja" && plan.job.second == "en")
        #expect(plan.job.secrets == .ask)
    }

    @Test func aModelNeedsAKeyANameAndTheConsent() throws {
        let pocket = Pocket(["api.openai.com": "sk-1"])
        let used = try plan(pocket, cloud)
        #expect(used.model == .used(.service(.openAI)) && used.job.model?.key == "sk-1")
        #expect(try plan(Pocket(), cloud).model == .incomplete(.service(.openAI)))
        #expect(try plan(pocket) { cloud($0); ModelConsent($0).remove("api.openai.com") }.model == .incomplete(.service(.openAI)))
        #expect(try plan(pocket) { cloud($0); $0[Key.model(of: .openAI)] = .none }.model == .incomplete(.service(.openAI)))
        // Whoever changes the address gets neither the consent nor the key.
        #expect(try plan(pocket) { cloud($0); $0[Key.modelEndpoint(of: .openAI)] = "https://evil.example/v1" }.job.model == nil)
    }

    @Test(arguments: [
        "com.apple.Passwords", "com.apple.Passwords.MenuBarExtra", "com.1Password.1password", "com.example.bank", "com.example.Bank.helper",
    ])
    func someAppsStayHere(app: String) throws {
        let pocket = Pocket(["api.openai.com": "sk-1"])
        let plan = try plan(pocket, app: app) { cloud($0); $0[Key.modelExcludedApps] = "com.example.bank" }
        #expect(plan.model == .excluded && plan.job.model == nil)
    }

    @Test func aModelOnThisMacMaySeeEverything() throws {
        let plan = try plan(Pocket(), app: "com.apple.Passwords") { preferences in
            preferences[Key.translateEngine] = .local
            preferences[Key.model(of: .ollama)] = ModelChoice(id: "m")
        }
        #expect(plan.model == .used(.service(.ollama)) && plan.job.model?.isOnThisMac == true && plan.job.model?.key == "")
    }

    private func assistant(_ preferences: Preferences) {
        preferences[Key.translateEngine] = .assistant
        preferences[Key.assistant] = .dsh
        ModelConsent(preferences).add(Assistant.dsh.consent)
    }

    @Test func anAssistantNeedsOnlyTheConsent() throws {
        let used = try plan(Pocket(), assistant)
        #expect(used.model == .used(.assistant(.dsh)) && used.job.assistant == AssistantChoice(.dsh) && used.job.model == nil)
        let chosen = try plan(Pocket()) { preferences in
            assistant(preferences)
            preferences[Key.assistantModel(of: .dsh)] = "deepseek-account/deepseek-v4-pro"
            preferences[Key.assistantEffort(of: .dsh)] = "low"
            // What was chosen for another one does not matter.
            preferences[Key.assistantModel(of: .codex)] = "gpt-6-sol"
        }
        #expect(chosen.job.assistant?.arguments == ["translate", "dsh", "deepseek-account/deepseek-v4-pro", "low"])
        // The consent is for one of them, not for all.
        let other = try plan(Pocket()) { assistant($0); $0[Key.assistant] = .codex }
        #expect(other.model == .incomplete(.assistant(.codex)) && other.job.assistant == nil)
    }

    /// It runs here, but thinks elsewhere.
    @Test(arguments: ["com.apple.Passwords", "com.apple.Passwords.MenuBarExtra", "com.example.bank"])
    func someAppsStayHereWithAnAssistantAsWell(app: String) throws {
        let plan = try plan(Pocket(), app: app) { assistant($0); $0[Key.modelExcludedApps] = "com.example.bank" }
        #expect(plan.model == .excluded && plan.job.assistant == nil)
    }
}
