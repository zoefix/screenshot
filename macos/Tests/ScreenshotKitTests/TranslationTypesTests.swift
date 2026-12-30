import Foundation
import Testing
@testable import ScreenshotKit

struct TranslationTypesTests {
    @Test func aKeyIsNeverPrinted() {
        let access = ModelAccess(.openAI, .chat, endpoint: "https://api.example", model: ModelChoice(id: "m"), key: "sk-secret")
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
        #expect(ModelAccess(.custom, .chat, endpoint: endpoint).isOnThisMac == isHere)
    }

    @Test func everyServiceHasASafeAddress() {
        for service in ModelService.all where service != .custom {
            for region in service.regions {
                let hosts = service.protocols(in: region).map { line -> String? in
                    let access = ModelAccess(service, line, endpoint: service.endpoint(in: region, for: line))
                    #expect(access.isOnThisMac == service.isLocal && (service.isLocal || access.endpoint.hasPrefix("https://")))
                    return access.host
                }
                // Another protocol needs neither another key nor another consent.
                #expect(Set(hosts).count == 1 && hosts[0] != nil, "\(service)")
                #expect((service.keyPage(in: region) != nil) == service.needsKey)
            }
        }
        #expect(ModelService.cloud.contains(.kimi) && ModelService.local == [.ollama, .lmStudio])
        #expect(ModelService(rawValue: "nobody") == nil && ModelService.custom.name == nil)
    }

    @Test func thePreferencesLeadToAModel() {
        let suite = "translation-access-\(UUID().uuidString)", preferences = Preferences(suite: suite)
        defer { UserDefaults().removePersistentDomain(forName: suite) }
        preferences[Key.modelRegion(of: .kimi)] = .world
        #expect(ModelAccess(.kimi, preferences) == ModelAccess(.kimi, .chat, endpoint: "https://api.moonshot.ai/v1"))
        preferences[Key.modelRegion(of: .kimi)] = .china
        preferences[Key.modelProtocol(of: .kimi)] = .messages
        preferences[Key.modelEffort(of: .kimi)] = .high
        preferences[Key.modelTemperature(of: .kimi)] = 0.5
        preferences[Key.modelLimit(of: .kimi)] = 8_000
        preferences[Key.modelSeesPicture(of: .kimi)] = false
        let model = ModelChoice(id: "kimi-k3", name: "Kimi K3", traits: ModelTraits(sees: true, efforts: [.low, .high], without: [.temperature]))
        preferences[Key.model(of: .kimi)] = model
        let access = ModelAccess(.kimi, preferences)
        #expect(access.protocol == .messages && access.endpoint == "https://api.moonshot.cn/anthropic" && access.model == model)
        #expect(access.options == ModelOptions(effort: .high, temperature: 0.5, limit: 8_000, sendsPicture: false))
        #expect(access.wishes.without == [.temperature] && access.wishes.efforts == [.low, .high] && access.way.service == "kimi")
        // What it does not offer does not count.
        preferences[Key.modelProtocol(of: .kimi)] = .interactions
        preferences[Key.modelRegion(of: .kimi)] = .unitedStates
        #expect(ModelAccess(.kimi, preferences).protocol == .chat && ModelService.kimi.region(preferences) != .unitedStates)
        preferences[Key.modelEndpoint(of: .kimi)] = " https://proxy.example/v1 "
        #expect(ModelAccess(.kimi, preferences).endpoint == "https://proxy.example/v1")
        // Whoever pastes an address need not know what it speaks.
        preferences[Key.modelEndpoint(of: .custom)] = "https://proxy.example/anthropic"
        #expect(ModelAccess(.custom, preferences).protocol == .messages)
        preferences[Key.modelProtocol(of: .custom)] = .responses
        #expect(ModelAccess(.custom, preferences).protocol == .responses)
    }

    @Test func peopleHaveTheirAccountWhereTheyLive() {
        #expect(ModelRegion.usual(for: .kimi, country: .chinaMainland) == .china && ModelRegion.usual(for: .kimi, country: .taiwan) == .world)
        #expect(ModelRegion.usual(for: .openAI, country: .chinaMainland) == .world && ModelRegion.usual(for: .kimi, country: nil) == .world)
    }

    @Test func aChoiceIsKeptWithWhatIsKnown() throws {
        let choice = ModelChoice(id: "a/b", name: "A \"B\"", traits: ModelTraits(sees: false, efforts: [], without: [.image]))
        #expect(ModelChoice.read(try #require(choice.stored)) == choice && ModelChoice.none.stored == nil)
        #expect(ModelChoice.read("a/b") == nil && ModelChoice.read(3) == nil)
        var traits = ModelTraits()
        traits.refuse([.stream, .image, .image])
        #expect(traits.without == [.image, .stream] && !traits.maySee)
        traits.forget(.image)
        #expect(traits.without == [.stream] && traits.maySee)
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
            model: ModelAccess(
                .ollama, .responses, endpoint: "http://localhost:11434/v1", model: ModelChoice(id: "m", traits: ModelTraits(efforts: [.on])),
                options: ModelOptions(effort: .on, limit: 5_000, extras: "{}")), secrets: .cover, onlyModel: true,
            glossary: Glossary([.init(word: "Aurora")]), page: page)
        #expect(try JSONDecoder().decode(TranslateJob.self, from: JSONEncoder().encode(job)) == job)
        let texts = LetterJob(region: job.region, scale: 2, page: page, texts: [3: "儲存"])
        #expect(try JSONDecoder().decode(LetterJob.self, from: JSONEncoder().encode(texts)) == texts)
        for problem in [ModelProblem.tooManyRequests(seconds: 3), .tooManyRequests(seconds: nil), .other(status: 500), .badKey] {
            let outcome = TranslationOutcome(problem: .missingLanguages(source: "ja", target: "en"), modelProblem: problem, secrets: 2, refused: [.image])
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
