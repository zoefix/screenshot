import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
import Testing
@testable import ReaderKit

struct ModelTranslatorTests {
    private final class Received: Sendable {
        private let items = Mutex<[TranslationItem]>([])
        var texts: [Int: String] { items.withLock { Dictionary($0.map { (Int($0.id), $0.text) }) { $1 } } }
        func add(_ new: [TranslationItem]) { items.withLock { $0 += new } }
    }

    private static func blocks(_ texts: String...) -> [TranslationBlock] { blocks(texts) }

    private static func blocks(_ texts: [String]) -> [TranslationBlock] {
        texts.enumerated().map { TranslationBlock(id: UInt32($0.offset + 1), kind: .paragraph, text: $0.element, maxChars: 0) }
    }

    private func translate(
        _ service: FakeService, _ blocks: [TranslationBlock], access: ModelAccess? = nil, picture: ModelPicture? = nil
    ) async -> (texts: [Int: String], problem: ModelProblem?, refused: Set<ModelWish>) {
        let received = Received()
        let outcome = await service.translator(access).translate(blocks, of: picture) { received.add($0) }
        return (received.texts, outcome.problem, outcome.refused)
    }

    @Test func translatesEverything() async {
        let service = FakeService { _, _ in .init(body: FakeService.stream([1: "開始", 2: "儲存"])) }
        let result = await translate(service, Self.blocks("Start", "Save"))
        #expect(result.texts == [1: "開始", 2: "儲存"] && result.problem == nil)
        let question = service.questions[0]
        #expect(service.questions.count == 1 && question.path == "/v1/chat/completions")
        #expect(question.headers["Authorization"] == "Bearer sk-1" && question.headers["User-Agent"] == "Screenshot")
        #expect(question.headers["Cookie"] == nil)
    }

    @Test func asksOnceMoreForWhatIsMissing() async {
        let service = FakeService { question, _ in
            .init(body: FakeService.stream(question.ids.contains(1) ? [1: "開始"] : [2: "儲存"]))
        }
        let result = await translate(service, Self.blocks("Start", "Save"))
        #expect(result.texts == [1: "開始", 2: "儲存"] && result.problem == nil)
        #expect(service.questions.map(\.ids) == [[1, 2], [2]])
    }

    @Test func doesNotAskForEver() async {
        let service = FakeService { _, _ in .init(body: FakeService.stream([1: "開始"])) }
        let result = await translate(service, Self.blocks("Start", "Save"))
        #expect(result.texts == [1: "開始"] && result.problem == .noAnswer)
        #expect(service.questions.count == 2)
    }

    @Test(arguments: [ModelProtocol.chat, .responses, .messages, .interactions]) func speaksEveryProtocol(_ protocol: ModelProtocol) async {
        let service = FakeService { _, _ in .init(body: FakeService.stream([1: "開始", 2: "儲存"], `protocol`)) }
        let result = await translate(service, Self.blocks("Start", "Save"), access: service.access(.custom, `protocol`), picture: .blank)
        #expect(result.texts == [1: "開始", 2: "儲存"] && result.problem == nil && result.refused.isEmpty)
        let question = service.questions[0], path = ["chat": "chat/completions", "responses": "responses", "messages": "messages", "interactions": "interactions"]
        #expect(service.questions.count == 1 && question.path == "/v1/" + path[`protocol`.rawValue]!)
        // Somebody else than Anthropic may look at either header.
        let keys: [String?] = switch `protocol` {
        case .chat, .responses: ["Bearer sk-1", nil, nil]
        case .messages: ["Bearer sk-1", "sk-1", nil]
        case .interactions: [nil, nil, "sk-1"]
        }
        #expect(["Authorization", "x-api-key", "x-goog-api-key"].map { name in question.headers.first { $0.key.lowercased() == name.lowercased() }?.value } == keys)
        #expect(question.body.contains("image/jpeg"))
    }

    @Test func theUserDecidesHowTheModelWorks() async {
        let service = FakeService { _, _ in .init(body: FakeService.stream([1: "開始"])) }
        let options = ModelOptions(effort: .high, temperature: 0.4, limit: 9_000, extras: #"{"service_tier":"flex"}"#)
        _ = await translate(service, Self.blocks("Start"), access: service.access(options: options))
        let body = service.questions[0].body
        for part in [#""reasoning_effort":"high""#, #""temperature":0.4"#, #""max_tokens":9000"#, #""service_tier":"flex""#] {
            #expect(body.contains(part), "\(part)")
        }
    }

    @Test(arguments: [400, 413, 422]) func asksInAPlainWayWhenItWasNotUnderstood(status: Int) async {
        let service = FakeService { question, _ in
            question.body.contains("response_format") ? .init(status: status, body: "{}") : .init(body: FakeService.stream([1: "開始"]))
        }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.texts == [1: "開始"] && result.problem == nil && result.refused.isEmpty)
        #expect(service.questions.count == 2)
    }

    /// Whoever gives up too early pays for an answer that nobody reads.
    @Test func whoeverThinksGetsMoreTime() throws {
        func patience(_ effort: ModelEffort?, without: [ModelWish] = [], isOnThisMac: Bool = false) throws -> Double {
            var access = FakeService { _, _ in .init() }.access(options: ModelOptions(effort: effort))
            access.model.traits.without = without
            let job = TranslationJob(target: "ja", blocks: Self.blocks("A"), glossary: [], image: nil)
            let request = try translationRequest(way: access.way, job: job, wishes: access.wishes)
            return ModelConnection.patience(with: request, isOnThisMac: isOnThisMac)
        }
        #expect(try patience(.low) == 90 && patience(.high) == 240 && patience(.max) == 540)
        // Nobody knows how long this one thinks by itself.
        #expect(try patience(nil) == 240)
        #expect(try patience(.low, isOnThisMac: true) == 240)
        // Everything at once comes at the end.
        #expect(try patience(.low, without: [.stream]) == 330)
        // The app chooses for the user, and this one always thinks for a while.
        let pro = ModelAccess(.openAI, .responses, endpoint: "https://api.openai.com/v1", model: ModelChoice(id: "gpt-5.5-pro"))
        let job = TranslationJob(target: "ja", blocks: Self.blocks("A"), glossary: [], image: nil)
        #expect(ModelConnection.patience(with: try translationRequest(way: pro.way, job: job, wishes: pro.wishes), isOnThisMac: false) == 240)
    }

    @Test func aModelOnThisMacAnswersOneAfterTheOther() {
        let here = ModelAccess(.ollama, .chat, endpoint: "http://localhost:11434/v1", model: ModelChoice(id: "m"))
        #expect(ServiceLine(ModelConnection(here)).mostRequests == 1)
        let elsewhere = ModelAccess(.ollama, .chat, endpoint: "https://ollama.example/v1", model: ModelChoice(id: "m"))
        #expect(ServiceLine(ModelConnection(elsewhere)).mostRequests == 3)
    }

    /// Only what the service names is left out, and everything else stays.
    @Test func leavesOutWhatTheServiceNames() async {
        let service = FakeService { question, _ in
            if question.body.contains("temperature") { return .init(status: 400, body: #"{"error":{"param":"temperature","message":"No"}}"#) }
            if question.body.contains("image_url") { return .init(status: 400, body: #"{"error":"this model does not support images"}"#) }
            return .init(body: FakeService.stream([1: "開始"]))
        }
        let access = service.access(options: ModelOptions(effort: .low, temperature: 1))
        let result = await translate(service, Self.blocks("Start"), access: access, picture: .blank)
        #expect(result.texts == [1: "開始"] && result.problem == nil && result.refused == [.temperature, .image])
        #expect(service.questions.count == 3)
        #expect(service.questions[2].body.contains("reasoning_effort") && service.questions[2].body.contains("response_format"))
        // Nobody has to find out twice.
        var wiser = access
        wiser.model.traits.refuse(result.refused)
        _ = await translate(service, Self.blocks("Start"), access: wiser, picture: .blank)
        #expect(service.questions.count == 4)
    }

    /// Some models do not write bit by bit.
    @Test func takesEverythingAtOnce() async {
        let service = FakeService { question, _ in
            question.body.contains(#""stream":true"#)
                ? .init(status: 400, body: #"{"error":{"message":"Your organization must be verified to stream this model.","param":"stream"}}"#)
                : .init(headers: ["Content-Type": "application/json"], body: FakeService.whole([1: "開始"]))
        }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.texts == [1: "開始"] && result.problem == nil && result.refused == [.stream])
    }

    @Test func aPictureMayBeTooLarge() async {
        let service = FakeService { question, _ in
            question.body.contains("image_url") ? .init(status: 413) : .init(body: FakeService.stream([1: "開始"]))
        }
        let result = await translate(service, Self.blocks("Start"), picture: .blank)
        // The next one may be smaller.
        #expect(result.texts == [1: "開始"] && result.problem == nil && result.refused.isEmpty)
        #expect(service.questions.count == 2 && service.questions[1].body.contains("response_format"))
    }

    @Test func anUnknownModelStaysUnknown() async {
        let service = FakeService { _, _ in .init(status: 400, body: #"{"error":{"code":"1211","message":"Unknown Model"}}"#) }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.problem == .unknownModel && service.questions.count == 1)
    }

    @Test func waitsForAMomentWhenAskedTo() async {
        let service = FakeService { _, number in
            number == 0 ? .init(status: 429, headers: ["Retry-After": "1"], body: "{}") : .init(body: FakeService.stream([1: "開始"]))
        }
        let start = ContinuousClock.now, result = await translate(service, Self.blocks("Start"))
        #expect(result.texts == [1: "開始"] && result.problem == nil)
        #expect(ContinuousClock.now - start >= .seconds(1))
    }

    @Test func doesNotWaitForMinutes() async {
        let service = FakeService { _, _ in .init(status: 429, headers: ["Retry-After": "120"], body: "{}") }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.texts.isEmpty && result.problem == .tooManyRequests(seconds: 120))
        #expect(service.questions.count == 1)
    }

    @Test func keepsWhatCameBeforeTheConnectionBroke() async {
        let service = FakeService { question, number in
            number == 0
                ? .init(body: FakeService.stream([1: "開始", 2: "儲存"], isComplete: false).components(separatedBy: "儲").first!, error: .networkConnectionLost)
                : .init(body: FakeService.stream([2: "儲存"]))
        }
        let result = await translate(service, Self.blocks("Start", "Save"))
        #expect(result.texts[2] == "儲存" && result.problem == nil)
    }

    @Test func tellsWhenNobodyIsThere() async {
        let service = FakeService { _, _ in .init(error: .notConnectedToInternet) }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.problem == .unreachable && service.questions.count == 1)
    }

    @Test func neverGoesToAnotherPlace() async {
        let other = FakeService { _, _ in .init(body: FakeService.stream([1: "開始"])) }
        let place = "https://\(other.host)/v1/chat/completions", service = FakeService { _, _ in .init(redirect: place) }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.texts.isEmpty && result.problem != nil)
        #expect(other.questions.isEmpty)
    }

    @Test(arguments: ["http://example.com/v1", "nonsense", "", "https://user:word@example.com/v1", "file:///etc/hosts"])
    func refusesAddressesThatAreNotSafe(address: String) async {
        let access = ModelAccess(.custom, .chat, endpoint: address, model: ModelChoice(id: "m"), key: "sk-1")
        let outcome = await ModelTranslator(access: access, target: "en", glossary: Glossary()) { ModelConnection(access) }.translate(Self.blocks("A"), of: nil) { _ in }
        #expect(outcome.problem == .badAddress)
        #expect(await ModelCheck.of(access) == ModelCheck(problem: .badAddress))
    }

    @Test(arguments: ["sk 1", "sk-1\r\nX-Other: 1", "鑰匙"]) func aKeyCannotBeMoreThanAKey(key: String) async {
        let service = FakeService { _, _ in .init() }
        let result = await translate(service, Self.blocks("Start"), access: service.access(key: key))
        #expect(result.problem == .badKey && service.questions.isEmpty)
    }

    @Test func aWrongKeyEndsAllRequests() async {
        let service = FakeService { _, _ in .init(status: 401, body: "{}") }
        let result = await translate(service, Self.blocks((0..<1000).map { "Text \($0)" }))
        #expect(result.problem == .badKey)
        #expect(service.questions.count <= 3)
    }

    @Test func splitsLongPagesAndKeepsTheirOrder() async {
        let many = Self.blocks((0..<300).map { "Text number \($0)" })
        #expect(ModelTranslator.parts(of: many).map(\.count) == [120, 120, 60])
        let long = Self.blocks([String](repeating: String(repeating: "a", count: 2_500), count: 5))
        #expect(ModelTranslator.parts(of: long).map(\.count) == [2, 2, 1])
        #expect(ModelTranslator.parts(of: []).isEmpty)
        let service = FakeService { question, _ in .init(body: FakeService.stream(Dictionary(uniqueKeysWithValues: question.ids.map { ($0, "文字 \($0 - 1)") }))) }
        let result = await translate(service, many)
        #expect(result.texts.count == 300 && result.problem == nil && result.texts[300] == "文字 299")
    }

    @Test(.timeLimit(.minutes(1))) func endsAtOnceWhenNobodyWaits() async {
        let service = FakeService { _, _ in .init(body: FakeService.stream([1: "開始"], isComplete: false), neverEnds: true) }
        let work = Task { await translate(service, Self.blocks("Start", "Save")) }
        while service.questions.isEmpty { await Task.yield() }
        try? await Task.sleep(for: .milliseconds(50))
        let start = ContinuousClock.now
        work.cancel()
        _ = await work.value
        #expect(ContinuousClock.now - start < .seconds(5))
    }
}
