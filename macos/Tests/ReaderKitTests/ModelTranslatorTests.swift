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

    private func translate(_ service: FakeService, _ blocks: [TranslationBlock], access: ModelAccess? = nil) async -> (texts: [Int: String], problem: ModelProblem?) {
        let received = Received()
        let problem = await service.translator(access).translate(blocks, of: nil) { received.add($0) }
        return (received.texts, problem)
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

    @Test(arguments: [400, 413, 422]) func asksInAPlainWayWhenItWasNotUnderstood(status: Int) async {
        let service = FakeService { question, _ in
            question.body.contains("response_format") ? .init(status: status, body: "{}") : .init(body: FakeService.stream([1: "開始"]))
        }
        let result = await translate(service, Self.blocks("Start"))
        #expect(result.texts == [1: "開始"] && result.problem == nil)
        #expect(service.questions.count == 2)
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
        let access = ModelAccess(service: .custom, endpoint: address, model: "m", key: "sk-1")
        #expect(await ModelTranslator(access: access, target: "en", glossary: Glossary()).translate(Self.blocks("A"), of: nil) { _ in } == .badAddress)
        #expect(await ModelTranslator.check(access) == ModelCheck(problem: .badAddress))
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

    // MARK: Checking a service

    @Test func listsModels() async {
        let service = FakeService { question, _ in
            question.path == "/v1/models" ? .init(body: #"{"data":[{"id":"small"},{"id":"large"}]}"#) : .init(status: 500)
        }
        let access = service.access(model: "")
        let check = await ModelTranslator.check(access) { service.connect(access) }
        #expect(check.problem == nil && Set(check.models.map(\.id)) == ["small", "large"])
    }

    @Test func triesTheChosenModel() async {
        let service = FakeService { question, _ in
            question.path == "/v1/models" ? .init(status: 404) : .init(status: 404, body: #"{"error":{"code":"model_not_found"}}"#)
        }
        let access = service.access()
        let check = await ModelTranslator.check(access) { service.connect(access) }
        #expect(check.problem == .unknownModel)
    }

    @Test func tellsThatAKeyIsWrong() async {
        let service = FakeService { _, _ in .init(status: 401, body: "{}") }
        let access = service.access(model: "")
        #expect(await ModelTranslator.check(access) { service.connect(access) } == ModelCheck(problem: .badKey))
    }
}
