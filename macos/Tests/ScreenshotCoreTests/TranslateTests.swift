import Foundation
import ScreenshotCore
import Testing

@Suite struct TranslateTests {
    private let blocks = [
        TranslationBlock(id: 1, kind: .heading, text: "Getting started with Aurora", maxChars: 22),
        TranslationBlock(id: 2, kind: .paragraph, text: "Press ⌘C to copy 5 files", maxChars: 0),
    ]

    private func way(_ service: String, _ protocol: TranslationProtocol, _ endpoint: String, _ model: String = "m") -> TranslationWay {
        TranslationWay(service: service, protocol: `protocol`, endpoint: endpoint, model: model)
    }

    private let usual = TranslationWishes(effort: nil, efforts: nil, temperature: nil, limit: nil, extras: "", without: [])

    @Test func keepsWhatNobodyMayChange() {
        let prepared = prepareTranslation(blocks: blocks, glossary: [TranslationTerm(word: "Aurora", translation: nil)])
        #expect(prepared == [
            .text(text: "Getting started with ⟦1⟧", kept: ["Aurora"]),
            .text(text: "Press ⟦1⟧ to copy 5 files", kept: ["⌘C"]),
        ])
        #expect(restoreTranslation(text: "按 ⟦1⟧ 拷貝 5 個檔案", kept: ["⌘C"]) == "按 ⌘C 拷貝 5 個檔案")
        #expect(restoreTranslation(text: "拷貝 5 個檔案", kept: ["⌘C"]) == nil)

        let address = TranslationBlock(id: 3, kind: .paragraph, text: "https://example.com", maxChars: 0)
        #expect(prepareTranslation(blocks: [address], glossary: []) == [.nothing])
    }

    @Test func asksForATranslation() throws {
        let image = TranslationImage(base64: "iVBORw0KGgo=", mediaType: "image/png")
        let job = TranslationJob(target: "zh-Hant-TW", blocks: blocks, glossary: [], image: image)
        let line = try #require(translationServices().first { $0.id == "anthropic" }?.sites[0].lines[0])
        let anthropic = way("anthropic", line.protocol, line.endpoint, "claude-haiku-5-5")
        let request = try translationRequest(way: anthropic, job: job, wishes: usual)
        #expect(request.url == "https://api.anthropic.com/v1/messages")
        #expect(request.headers["Content-Type"] == "application/json")
        #expect(request.keys == [TranslationKeyPlace(header: "x-api-key", prefix: "")])
        #expect(request.wishes.contains(.image) && request.wishes.contains(.effort))
        let json = try JSONSerialization.jsonObject(with: request.body)
        let body = try #require(json as? [String: Any])
        let model = body["model"] as? String, isStream = body["stream"] as? Bool
        #expect(model == "claude-haiku-5-5" && isStream == true)
        #expect(body.keys.contains("output_config"))

        var plain = usual
        plain.effort = .max
        plain.without = [.image, .effort]
        let local = try translationRequest(way: way("ollama", .chat, "http://localhost:11434"), job: job, wishes: plain)
        #expect(local.url == "http://localhost:11434/v1/chat/completions" && local.wishes == [.form, .stream])
        #expect(local.keys == [TranslationKeyPlace(header: "Authorization", prefix: "Bearer ")])
        #expect(!String(decoding: local.body, as: UTF8.self).contains("iVBORw0KGgo="))
    }

    @Test func sendsNothingToAnUnsafeAddress() {
        func reason(_ endpoint: String) -> TranslationEndpointError? {
            #expect(throws: TranslationEndpointError.self) {
                try translationInquiry(way: way("custom", .chat, endpoint))
            }
        }
        #expect(reason("http://example.com") == .NotEncrypted)
        #expect(reason("https://anna:secret@example.com") == .HasCredentials)
        #expect(reason("http://0x7f000001") == .Malformed)
    }

    /// The parts end in the middle of characters, and the second translation has a wrong number.
    @Test func handsOutTranslationsWhileTheyArrive() {
        let stream = #"""
            data: {"choices":[{"index":0,"delta":{"content":"{\"items\":[{\"id\":1,\"text\":\"開始使用 Aurora\"}"}}]}

            data: {"choices":[{"index":0,"delta":{"content":",{\"id\":2,\"text\":\"按 ⌘C 拷貝 6 個檔案\"}]}"}}]}

            data: [DONE]


            """#
        let bytes = Data(stream.utf8), answer = TranslationAnswer(protocol: .chat, blocks: blocks)
        #expect(answer.missing() == [1, 2] && !answer.isOver())
        var items: [TranslationItem] = []
        for start in stride(from: 0, to: bytes.count, by: 7) {
            items += answer.push(bytes: bytes[start..<min(start + 7, bytes.count)])
        }
        items += answer.finish()
        #expect(items == [TranslationItem(id: 1, text: "開始使用 Aurora")])
        #expect(answer.missing() == [2] && answer.failure() == nil && answer.isOver())
    }

    @Test func saysWhyThereIsNoTranslation() {
        let body = Data(#"{"error":{"code":"rate_limit_exceeded","message":"Slow down"}}"#.utf8), openAI = way("openai", .chat, "https://api.openai.com/v1")
        #expect(translationFailure(way: openAI, status: 429, body: body, retryAfter: "20") == .tooManyRequests(seconds: 20))
        #expect(translationFailure(way: openAI, status: 401, body: Data(), retryAfter: nil) == .badKey)
        #expect(translationFailure(way: openAI, status: 418, body: Data(), retryAfter: nil) == .other(status: 418))
        #expect(translationComplaint(body: Data(#"{"error":{"param":"reasoning_effort"}}"#.utf8)) == .effort)
        #expect(translationComplaint(body: body) == nil)
    }

    @Test func checksWhatTheUserAdds() throws {
        try checkTranslationExtras(text: #"{"service_tier":"flex"}"#)
        #expect(throws: TranslationExtrasError.Reserved(name: "model")) { try checkTranslationExtras(text: #"{"model":"x"}"#) }
        #expect(throws: TranslationExtrasError.Malformed) { try checkTranslationExtras(text: "flex") }
    }

    @Test func listsTheModelsThatCanTranslate() {
        let body = Data(#"{"data":[{"id":"gpt-6-luna"},{"id":"text-embedding-3-large"}]}"#.utf8)
        let openAI = way("openai", .responses, "https://api.openai.com/v1")
        let page = translationModels(way: openAI, asked: "https://api.openai.com/v1/models", body: body)
        #expect(page.models.map(\.id) == ["gpt-6-luna"] && page.next == nil && page.failure == nil)
        #expect(page.models[0].traits.sees == true && page.models[0].traits.efforts?.contains(.max) == true)
    }

    @Test func writesChineseTheOtherWay() {
        #expect(toTraditional(text: "软件 鼠标 程序 ⟦1⟧ OK") == "軟體 滑鼠 程式 ⟦1⟧ OK")
        #expect(toSimplified(text: "軟體 滑鼠 程式 ⟦1⟧ OK") == "软件 鼠标 程序 ⟦1⟧ OK")
    }

    @Test func knowsLanguages() {
        #expect(translationLanguages().contains(TranslationLanguage(tag: "zh-Hant", name: "繁體中文")))
        #expect(isSameLanguage(one: "zh-TW", other: "zh-Hant") && !isSameLanguage(one: "zh-TW", other: "zh-CN"))
        #expect(mainLanguage(text: "要儲存變更嗎？") == "zh-Hant")
        #expect(mainLanguage(text: "123") == nil)
    }
}
