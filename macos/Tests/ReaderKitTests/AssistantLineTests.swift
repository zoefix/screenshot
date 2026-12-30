import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
import Testing
@testable import ReaderKit

/// Stands for the program that asks an assistant. Says the lines of the script, waiting for a question wherever there is nil.
private final class FakeAssistant: Sendable {
    let line: AssistantLine
    private let asked = Asked()
    private let work: Task<Void, Never>

    private final class Asked: Sendable {
        let questions = Mutex<[String]>([])
    }

    init(_ script: [String?], staysOpen: Bool = false, onWait: @escaping @Sendable (Double) -> Void = { _ in }) {
        let questions = Pipe(), answers = Pipe()
        // Whoever has heard enough is gone before the last line, and that must not end the tests.
        _ = fcntl(answers.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
        line = AssistantLine(questions: questions.fileHandleForWriting, answers: answers.fileHandleForReading, patience: 0.05, onWait: onWait)
        let inbox = LineInbox(questions.fileHandleForReading), output = answers.fileHandleForWriting, asked = asked
        work = Task {
            for step in script {
                if let step {
                    try? output.write(contentsOf: Data((step + "\n").utf8))
                } else if let question = await inbox.next() {
                    asked.questions.withLock { $0.append(String(decoding: question, as: UTF8.self)) }
                }
            }
            // As long as somebody might ask something more.
            if staysOpen { while await inbox.next() != nil {} }
            try? output.close()
        }
    }

    var questions: [String] { asked.questions.withLock { $0 } }
    /// Returns once nobody can ask anything any more.
    func isGone() async { await work.value }
}

@Suite(.timeLimit(.minutes(1))) struct AssistantLineTests {
    private static let ready = #"{"ready":{"model":"m","sees":true}}"#, blind = #"{"ready":{"model":"m","sees":false}}"#, end = #"{"end":true}"#
    private static let start = say(#"{"items":[{"id":1,"text":"開始"}"#), save = say(#",{"id":2,"text":"儲存"}"#)

    private static func say(_ text: String) -> String {
        String(decoding: try! JSONEncoder().encode(["say": text]), as: UTF8.self)
    }

    private final class Waits: Sendable {
        private let all = Mutex<[Double]>([])
        var seconds: [Double] { all.withLock { $0 } }
        func add(_ new: Double) { all.withLock { $0.append(new) } }
    }

    private final class Received: Sendable {
        private let items = Mutex<[TranslationItem]>([])
        var texts: [Int: String] { items.withLock { Dictionary($0.map { (Int($0.id), $0.text) }) { $1 } } }
        func add(_ new: [TranslationItem]) { items.withLock { $0 += new } }
    }

    private func translate(_ assistant: FakeAssistant, _ texts: String...) async -> (texts: [Int: String], problem: ModelProblem?) {
        let blocks = texts.enumerated().map { TranslationBlock(id: UInt32($0.offset + 1), kind: .button, text: $0.element, maxChars: 0) }
        let received = Received()
        let problem = await ModelTranslator(target: "zh-Hant", glossary: Glossary()) { assistant.line }.translate(blocks, of: nil) { received.add($0) }.problem
        return (received.texts, problem)
    }

    @Test func aQuestionAndItsAnswer() async throws {
        let assistant = FakeAssistant([Self.ready, nil, Self.say("{\"items\":[{\"id\":1,\"te"), Self.say("xt\":\"開始\"},{\"id\":2,\"text\":\"儲存\"}]}"), Self.end])
        let result = await translate(assistant, "Start", "Save")
        #expect(result.texts == [1: "開始", 2: "儲存"] && result.problem == nil)
        let question = try #require(assistant.questions.first)
        #expect(assistant.questions.count == 1 && question.contains("Start") && question.contains("zh-Hant"))
        assistant.line.hangUp()
        await assistant.isGone()
    }

    @Test func whatIsMissingIsAskedForOnceMore() async {
        let assistant = FakeAssistant([
            Self.ready, nil, Self.say(#"{"items":[{"id":1,"text":"開始"}]}"#), Self.end, nil, Self.say(#"{"items":[{"id":2,"text":"儲存"}]}"#), Self.end,
        ])
        let result = await translate(assistant, "Start", "Save")
        #expect(result.texts == [1: "開始", 2: "儲存"] && result.problem == nil)
        #expect(assistant.questions.count == 2 && !assistant.questions[1].contains("Start"))
    }

    @Test(arguments: [
        (AssistantTrouble.missing, ModelProblem.missing), (.old, .tooOld), (.strange, .strange), (.rights, .strange), (.login, .signedOut),
        (.limit, .noCredit), (.offline, .unreachable), (.slow, .noAnswer), (.model, .unknownModel), (.other, .other(status: 0)),
    ]) func whatWentWrongIsKnown(trouble: AssistantTrouble, problem: ModelProblem) async {
        let line = "{\"trouble\":{\"kind\":\"\(trouble.rawValue)\",\"code\":\"x\"}}"
        let atOnce = FakeAssistant([line]), later = FakeAssistant([Self.ready, nil, Self.say("{"), line])
        #expect(await translate(atOnce, "Start").problem == problem && atOnce.questions.isEmpty)
        #expect(await translate(later, "Start").problem == problem)
    }

    /// A model may go on about something else for minutes, and nothing here says that it ends.
    @Test func nobodyWaitsForWhatComesAfterTheLastTranslation() async {
        let assistant = FakeAssistant([Self.ready, nil, Self.start, Self.save, Self.say("And now")], staysOpen: true)
        let result = await translate(assistant, "Start", "Save")
        #expect(result.texts == [1: "開始", 2: "儲存"] && result.problem == nil)
        assistant.line.hangUp()
        await assistant.isGone()
    }

    @Test func anAnswerThatGoesOnIsStoppedBeforeTheNextQuestion() async throws {
        let assistant = FakeAssistant([Self.ready, nil, Self.start, nil, Self.say("And now"), Self.end, nil, Self.start, Self.end])
        let block = TranslationBlock(id: 1, kind: .button, text: "Start", maxChars: 0)
        for _ in 0..<2 {
            let received = Received(), job = TranslationJob(target: "zh-Hant", blocks: [block], glossary: [], image: nil)
            try await assistant.line.ask(job, without: [], assistant.line.answer(to: [block])) { received.add($0) }
            #expect(received.texts == [1: "開始"])
        }
        #expect(assistant.questions.count == 3 && assistant.questions[1] == #"{"stop":true}"#)
    }

    /// Whoever keeps the process alive has to know. Every translation counts as a sign of life, so it is said again after each.
    @Test func itSaysForHowLongThereMayBeNothing() async {
        let waits = Waits()
        let assistant = FakeAssistant([#"{"wait":360}"#, Self.ready, nil, #"{"wait":900}"#, Self.start, Self.save, Self.end]) { waits.add($0) }
        let result = await translate(assistant, "Start", "Save")
        #expect(result.problem == nil && waits.seconds == [360, 900, 900, 900])
    }

    /// It is asked again after a moment, but there is nobody any more.
    @Test func oneThatHasNoTimeStaysThatWay() async {
        let assistant = FakeAssistant([Self.ready, nil, #"{"trouble":{"kind":"busy","code":"x"}}"#])
        #expect(await translate(assistant, "Start").problem == .overloaded)
    }

    @Test(arguments: [[], ["nonsense"], [ready], [ready, nil], ["[]"], [end]] as [[String?]]) func silenceIsNoAnswer(script: [String?]) async {
        let result = await translate(FakeAssistant(script), "Start")
        #expect(result.texts.isEmpty && result.problem == .noAnswer)
    }

    @Test func onlyWhoSeesGetsThePicture() async throws {
        let picture = TranslationImage(base64: "AAAA", mediaType: "image/jpeg"), block = TranslationBlock(id: 1, kind: .button, text: "Start", maxChars: 0)
        for (greeting, sees) in [(Self.ready, true), (Self.blind, false)] {
            let assistant = FakeAssistant([greeting, nil, Self.end])
            let job = TranslationJob(target: "ja", blocks: [block], glossary: [], image: picture)
            try await assistant.line.ask(job, without: [], assistant.line.answer(to: [block])) { _ in }
            #expect(assistant.questions[0].contains("AAAA") == sees)
        }
    }

    @Test func aLongQuestionGoesThroughAPipe() async throws {
        let picture = TranslationImage(base64: String(repeating: "A", count: 2_000_000), mediaType: "image/jpeg")
        let block = TranslationBlock(id: 1, kind: .button, text: "Start", maxChars: 0), assistant = FakeAssistant([Self.ready, nil, Self.end])
        try await assistant.line.ask(
            TranslationJob(target: "ja", blocks: [block], glossary: [], image: picture), without: [], assistant.line.answer(to: [block])) { _ in }
        #expect(assistant.questions[0].utf8.count > 2_000_000)
    }

    @Test func everythingStopsWithTheTask() async throws {
        let assistant = FakeAssistant([Self.ready, nil], staysOpen: true)
        let work = Task { await translate(assistant, "Start") }
        while assistant.questions.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        work.cancel()
        _ = await work.value
        assistant.line.hangUp()
        // It notices that nobody is there any more.
        await assistant.isGone()
    }
}
