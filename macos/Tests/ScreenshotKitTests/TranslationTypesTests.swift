import Foundation
import Testing
@testable import ScreenshotKit

struct TranslationTypesTests {
    @Test func aKeyIsNeverPrinted() {
        let access = ModelAccess(service: .openAI, endpoint: "https://api.example", model: "m", key: "sk-secret")
        let job = TranslateJob(region: .zero, scale: 2, target: "zh-Hant", second: "en", model: access)
        var dumped = ""
        dump(job, to: &dumped)
        dump(KeyOrder(.keep, access), to: &dumped)
        for text in ["\(access)", String(reflecting: access), "\(job)", String(reflecting: job), dumped] {
            #expect(!text.contains("sk-secret"))
        }
    }

    @Test(arguments: [
        ("http://localhost:11434/v1", true), ("http://127.0.0.1/v1", true), ("http://[::1]:80", true), ("https://api.openai.com/v1", false),
        ("https://localhost.example.com", false), ("https://127.0.0.1.example.com", false), ("https://127.1", false), ("", false), ("nonsense", false),
    ])
    func knowsWhatStaysOnThisMac(endpoint: String, isHere: Bool) {
        #expect(ModelAccess(service: .custom, endpoint: endpoint, model: "").isOnThisMac == isHere)
    }

    @Test func everyServiceHasASafeAddress() {
        for service in ModelService.cloud where service != .custom {
            #expect(service.usualEndpoint.hasPrefix("https://") && ModelAccess.host(of: service.usualEndpoint) != nil)
        }
        for service in ModelService.local {
            #expect(ModelAccess(service: service, endpoint: service.usualEndpoint, model: "").isOnThisMac)
        }
    }

    @Test func theGlossaryStaysTidy() throws {
        var glossary = Glossary([.init(word: "Aurora"), .init(word: " build \n time ", translation: "建置時間")])
        #expect(glossary.entries.map(\.word) == ["Aurora", "build time"])
        glossary.set(.init(word: "aurora", translation: "極光"))
        #expect(glossary.entries.first == .init(word: "aurora", translation: "極光"))
        let isAdded = glossary.set(.init(word: "  "))
        #expect(!isAdded)
        glossary.set(.init(word: "Mac", translation: "Mac"))
        #expect(glossary.entries.last == .init(word: "Mac"))
        let stored = try #require(glossary.stored)
        #expect(Glossary.read(stored) == glossary)
        #expect(Glossary.read("{") == nil && Glossary.read(3) == nil)
        for number in 0..<300 { glossary.set(.init(word: "word \(number)")) }
        #expect(glossary.entries.count == Glossary.limit)
    }

    @Test func jobsSurviveTheirJourney() throws {
        let page = TranslationPage(
            blocks: [PageBlock(id: 3, kind: .button, text: "Save", area: .zero, lines: [.zero], language: "en", isKept: false)],
            source: "en", target: "zh-Hant", secrets: [FoundSecret(kind: .card, areas: [.zero])])
        let job = TranslateJob(
            region: CGRect(x: 1, y: 2, width: 3, height: 4), scale: 2, target: "zh-Hant", second: "en",
            model: ModelAccess(service: .ollama, endpoint: ModelService.ollama.usualEndpoint, model: "m"), secrets: .cover, onlyModel: true,
            glossary: Glossary([.init(word: "Aurora")]), page: page)
        #expect(try JSONDecoder().decode(TranslateJob.self, from: JSONEncoder().encode(job)) == job)
        let texts = LetterJob(region: job.region, scale: 2, page: page, texts: [3: "儲存"])
        #expect(try JSONDecoder().decode(LetterJob.self, from: JSONEncoder().encode(texts)) == texts)
        for problem in [ModelProblem.tooManyRequests(seconds: 3), .tooManyRequests(seconds: nil), .other(status: 500), .badKey] {
            let outcome = TranslationOutcome(problem: .missingLanguages(source: "ja", target: "en"), modelProblem: problem, secrets: 2)
            #expect(try JSONDecoder().decode(TranslationOutcome.self, from: JSONEncoder().encode(outcome)) == outcome)
        }
    }

    @Test func theSecondLanguageIsAnotherOne() {
        let suite = "translation-types-\(UUID().uuidString)", preferences = Preferences(suite: suite)
        defer { UserDefaults().removePersistentDomain(forName: suite) }
        for target in ["zh-Hant", "en", "ja"] {
            preferences[Key.translateTarget] = target
            #expect(TranslationLanguages.target(preferences) == target)
            preferences[Key.translateSecond] = target
            #expect(TranslationLanguages.second(preferences) != target)
        }
        preferences[Key.translateTarget] = "no language"
        #expect(TranslationLanguages.target(preferences) != "no language")
    }

    @Test func commandsNameACaptureAndNothingElse() {
        let id = UUID().uuidString
        #expect(AgentCommand(text: "translateCapture/\(id)") == .translateCapture(id))
        #expect(AgentCommand(text: AgentCommand.translateCapture(id).text) == .translateCapture(id))
        #expect(AgentCommand(text: "translateCapture/../\(id)") == nil)
    }
}

@Suite struct AssistantTests {
    @Test func aConsentIsForOneAssistant() {
        for assistant in Assistant.allCases { #expect(Assistant(consent: assistant.consent) == assistant) }
        #expect(["codex", "assistant/", "assistant/claude", "api.openai.com", ""].allSatisfy { Assistant(consent: $0) == nil })
        #expect(!Assistant.allCases.contains { $0.name.contains("Claude") || $0.company == "Anthropic" })
    }

    @Test func argumentsLeaveNoGaps() {
        #expect(AssistantChoice(.agy).arguments == ["translate", "agy"])
        #expect(AssistantChoice(.agy, model: "gemini-helium", effort: "low").arguments == ["translate", "agy", "gemini-helium", "low"])
        #expect(AssistantChoice(.agy, effort: "low").arguments == ["translate", "agy"], "an effort is nothing without a model")
    }

    @Test func aJobSaysWhetherAnybodyElseTakesPart() throws {
        var job = TranslateJob(region: .zero, scale: 1, target: "ja", second: "en")
        #expect(!job.isRefined)
        job.assistant = AssistantChoice(.codex)
        #expect(job.isRefined)
        #expect(try JSONDecoder().decode(TranslateJob.self, from: JSONEncoder().encode(job)) == job)
    }
}
