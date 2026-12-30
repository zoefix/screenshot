import Foundation
import ScreenshotKit
import Testing
@testable import StudioUI

/// Knows what it is told to know.
private struct ScriptedLook: AssistantLooking {
    var known: [AssistantReport] = []

    func reports() -> AsyncStream<AssistantReport> {
        AsyncStream { continuation in
            known.forEach { continuation.yield($0) }
            continuation.finish()
        }
    }
}

@Suite struct AssistantSetupTests {
    private let suite = "screenshot-assistants-\(UUID().uuidString)"

    private func setup(_ look: ScriptedLook) -> (AssistantSetup, Preferences) {
        let store = Preferences(suite: suite)
        return (AssistantSetup(preferences: PreferenceModel(store: store), look: look), store)
    }

    private static let codex = AssistantReport(
        .codex,
        models: [
            .init(id: "gpt-6-luna", name: "GPT-6-Luna", efforts: ["low", "high"], effort: "low"),
            .init(id: "gpt-5", name: "GPT-5"),
        ], usual: .init(model: "gpt-6-luna", effort: "low"))

    @Test func everyAssistantGetsAnAnswer() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let (setup, _) = setup(ScriptedLook(known: [Self.codex, AssistantReport(.agy, trouble: .login)]))
        setup.open()
        #expect(setup.isLooking)
        await setup.settle()
        #expect(!setup.isLooking && setup.reports[.codex] == Self.codex && setup.reports[.agy]?.trouble == .login)
        #expect(setup.reports[.dsh]?.trouble == .other && setup.reports[.qwen]?.trouble == .other)
        #expect(setup.usualModel == "GPT-6-Luna")
    }

    @Test func nothingIsSentWithoutTheConsent() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let (setup, store) = setup(ScriptedLook(known: [Self.codex]))
        setup.choose(.codex)
        #expect(!setup.isAllowed && ModelConsent(store).hosts.isEmpty)
        setup.use()
        #expect(setup.asksAbout == .codex && !setup.isAllowed)
        // The user has changed their mind.
        setup.choose(.qwen)
        setup.agree()
        #expect(ModelConsent(store).hosts.isEmpty)
        setup.choose(.codex)
        setup.use()
        setup.agree()
        #expect(setup.isAllowed && ModelConsent(store).hosts == [Assistant.codex.consent])
        setup.choose(.dsh)
        #expect(!setup.isAllowed, "it is for one of them only")
        setup.choose(.codex)
        setup.stop()
        #expect(!setup.isAllowed)
    }

    @Test func anEffortBelongsToItsModel() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let (setup, store) = setup(ScriptedLook(known: [Self.codex]))
        setup.open()
        await setup.settle()
        #expect(setup.efforts.isEmpty)
        setup.choose(model: "gpt-6-luna")
        #expect(setup.efforts == ["low", "high"])
        setup.choose(effort: "high")
        #expect(store[Key.assistantEffort(of: .codex)] == "high")
        setup.choose(model: "gpt-5")
        #expect(setup.efforts.isEmpty && setup.effort.isEmpty)
    }

    /// Somebody else gets the texts with the first one, and the other two are part of a plan.
    private static let qwen = [
        AssistantReport.Model(id: "openrouter.ai/qwen4-max", name: "qwen4-max", efforts: ["high"], by: "openrouter.ai", paid: true),
        AssistantReport.Model(id: "qwen4-max", name: "qwen4-max", by: "Token Plan"), AssistantReport.Model(id: "glm-5.3", name: "glm-5.3"),
    ]

    @Test func aModelOfSomebodyElseNeedsAConsentOfItsOwn() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let (setup, store) = setup(ScriptedLook(known: [AssistantReport(.qwen, models: Self.qwen, usual: .init(model: "qwen4-max"))]))
        setup.choose(.qwen)
        setup.open()
        await setup.settle()
        setup.use()
        #expect(setup.asksAbout == .qwen && setup.wanted == nil)
        setup.agree()
        setup.choose(model: "glm-5.3")
        #expect(setup.isAllowed && setup.asksAbout == nil && setup.model == "glm-5.3")

        setup.choose(model: Self.qwen[0].id)
        #expect(setup.asksAbout == .qwen && setup.wanted == Self.qwen[0] && setup.model == "glm-5.3", "nothing changes before the user agrees")
        #expect(setup.selected == Self.qwen[0].id)
        setup.asksAbout = nil
        setup.agree()
        #expect(store[Key.assistantModel(of: .qwen)] == "glm-5.3" && setup.selected == "glm-5.3")
        setup.choose(model: Self.qwen[0].id)
        setup.agree()
        #expect(setup.isAllowed && setup.chosen == Self.qwen[0] && setup.efforts == ["high"])

        // Whoever begins again has to hear once more where the texts go.
        setup.stop()
        setup.use()
        #expect(setup.wanted == Self.qwen[0])
        setup.agree()
        setup.choose(model: "")
        #expect(setup.asksAbout == nil && setup.model.isEmpty && setup.selected.isEmpty && setup.hasModel)
    }

    @Test func nothingIsUsedUnaskedIfEverythingCostsExtra() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let (setup, store) = setup(ScriptedLook(known: [AssistantReport(.qwen, models: [Self.qwen[0]])]))
        setup.choose(.qwen)
        setup.open()
        await setup.settle()
        #expect(!setup.hasModel && setup.usualModel == nil)
        setup.choose(model: Self.qwen[0].id)
        #expect(!setup.hasModel && !setup.isAllowed && setup.wanted?.by == "openrouter.ai")
        setup.agree()
        #expect(setup.hasModel && setup.isAllowed && store[Key.assistantModel(of: .qwen)] == Self.qwen[0].id)
    }

    /// What the program says, see `core/screenshot-assistants/src/look.rs`.
    @Test func reportsAreRead() throws {
        let line = """
            {"assistant":"dsh","models":[{"by":"API","effort":"high","efforts":["off","high"],"id":"deepseek-official/x","name":"X","paid":true}],\
            "usual":{"effort":"off","model":"deepseek-official/x"}}
            """
        let report = try JSONDecoder().decode(AssistantReport.self, from: Data(line.utf8))
        let model = AssistantReport.Model(id: "deepseek-official/x", name: "X", efforts: ["off", "high"], effort: "high", by: "API", paid: true)
        #expect(report == AssistantReport(.dsh, models: [model], usual: .init(model: "deepseek-official/x", effort: "off")))
        let missing = try JSONDecoder().decode(AssistantReport.self, from: Data(#"{"assistant":"agy","trouble":"missing","models":[]}"#.utf8))
        #expect(missing == AssistantReport(.agy, trouble: .missing))
        let refused = try JSONDecoder().decode(AssistantReport.self, from: Data(#"{"assistant":"codex","trouble":"rights","models":[]}"#.utf8))
        #expect(refused == AssistantReport(.codex, trouble: .rights))
    }

    @Test func theProgramIsAskedForAllOfThem() async throws {
        let program = FileManager.default.temporaryDirectory.appending(path: "look-\(UUID().uuidString)")
        try Data("#!/bin/sh\n[ \"$*\" = look ] && echo '{\"assistant\":\"qwen\",\"models\":[]}'; echo nonsense; exec cat\n".utf8).write(to: program)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: program.path)
        defer { try? FileManager.default.removeItem(at: program) }
        for await report in AssistantLook(program: program).reports() {
            #expect(report == AssistantReport(.qwen))
            // Nobody listens any more, so the program goes.
            break
        }
        for await _ in AssistantLook(program: URL(filePath: "/nowhere/assistants")).reports() { Issue.record("there is nobody") }
    }
}
