import Foundation
import ScreenshotKit
import Testing
@testable import ReaderKit

struct ModelCheckTests {
    private func check(_ service: FakeService, _ access: ModelAccess) async -> ModelCheck {
        await ModelCheck.of(access) { service.connect(access) }
    }

    // MARK: Models

    @Test func listsModelsWithWhatTheyCanDo() async {
        let service = FakeService { question, _ in
            question.path == "/v1/models"
                ? .init(body: #"{"data":[{"id":"deepseek-flash","name":"Flash","input_modalities":["text","image"]},{"id":"tuned"}]}"#) : .init(status: 500)
        }
        let check = await check(service, service.access(model: ""))
        #expect(check.problem == nil && check.models.map(\.id) == ["deepseek-flash", "tuned"])
        #expect(check.models[0] == ModelChoice(id: "deepseek-flash", name: "Flash", traits: ModelTraits(sees: true, efforts: [.off, .low, .high, .max])))
        #expect(check.models[1].traits == ModelTraits())
        #expect(service.questions.map(\.path) == ["/v1/models"] && service.questions[0].body.isEmpty)
    }

    @Test func readsAListToTheEnd() async {
        let service = FakeService { _, number in
            .init(body: #"{"has_more":\#(number < 2),"last_id":"m\#(number)","data":[{"id":"m\#(number)"},{"id":"m0"}]}"#)
        }
        let check = await check(service, service.access(model: ""))
        #expect(check.models.map(\.id) == ["m0", "m1", "m2"] && service.questions.count == 3)
    }

    /// Whoever never comes to an end is not listened to for ever.
    @Test(.timeLimit(.minutes(1))) func anEndlessListEnds() async {
        let service = FakeService { _, number in .init(body: #"{"has_more":true,"last_id":"m\#(number)","data":[{"id":"m\#(number)"}]}"#) }
        #expect(await check(service, service.access(model: "")).models.count == 50)
    }

    @Test func triesTheNextListWhenThereIsNone() async {
        let service = FakeService { question, _ in
            question.path == "/api/v1/models" ? .init(status: 404) : .init(body: #"{"data":[{"id":"local"}]}"#)
        }
        let check = await check(service, service.access(.lmStudio, model: "", key: ""))
        #expect(check.problem == nil && check.models.map(\.id) == ["local"])
        #expect(service.questions.map(\.path) == ["/api/v1/models", "/v1/models"])
        #expect(service.questions.allSatisfy { $0.headers["Authorization"] == nil })
    }

    @Test func nobodyHasToHaveAList() async {
        let service = FakeService { _, _ in .init(status: 404) }
        #expect(await check(service, service.access(model: "")) == ModelCheck())
    }

    @Test(arguments: [(401, "{}"), (200, #"{"code":1001,"msg":"Authentication failed","success":false}"#)])
    func tellsThatAKeyIsWrong(status: Int, body: String) async {
        let service = FakeService { _, _ in .init(status: status, body: body) }
        #expect(await check(service, service.access(model: "")) == ModelCheck(problem: .badKey))
    }

    /// OpenRouter shows its models to everybody.
    @Test func aListIsNoProofForAKey() async {
        let service = FakeService { question, _ in question.path == "/v1/key" ? .init(status: 401, body: "{}") : .init(body: #"{"data":[{"id":"a"}]}"#) }
        #expect(await check(service, service.access(.openRouter, model: "")) == ModelCheck(problem: .badKey))
        #expect(service.questions.map(\.path) == ["/v1/key"])
    }

    // MARK: The chosen model

    private static let done = FakeService.Answer(body: FakeService.stream([1: "おはようございます"]))

    @Test func triesTheChosenModelWithEverything() async {
        let service = FakeService { _, _ in Self.done }
        let check = await check(service, service.access(options: ModelOptions(effort: .low)))
        #expect(check.problem == nil && check.traits == ModelTraits() && (check.seconds ?? -1) >= 0)
        #expect(service.questions.count == 1 && service.questions[0].path == "/v1/chat/completions")
        #expect(service.questions[0].body.contains("image/jpeg") && service.questions[0].body.contains("reasoning_effort"))
        let blind = FakeService { _, _ in Self.done }
        _ = await self.check(blind, blind.access(options: ModelOptions(sendsPicture: false)))
        #expect(!blind.questions[0].body.contains("image/jpeg"))
    }

    @Test func findsOutWhatTheModelDoesNotAccept() async {
        let service = FakeService { question, _ in
            question.body.contains("temperature") ? .init(status: 400, body: #"{"error":{"message":"Unsupported parameter: temperature"}}"#) : Self.done
        }
        var access = service.access(options: ModelOptions(temperature: 0.5))
        // This has been true once, and is not any more.
        access.model.traits.without = [.image]
        #expect(await check(service, access).traits?.without == [.temperature])
    }

    /// The service only says that something is wrong.
    @Test func findsOutEvenWhenNobodySaysWhatItIs() async {
        let service = FakeService { question, _ in
            question.body.contains("temperature") || question.body.contains("image_url") ? .init(status: 400, body: "{}") : Self.done
        }
        let check = await check(service, service.access(options: ModelOptions(effort: .low, temperature: 0.5)))
        #expect(check.problem == nil && check.traits?.without == [.image, .temperature])
        #expect(service.questions.count <= 9)
    }

    /// Neither of them is wrong by itself, but both together are.
    @Test func someThingsDoNotGetAlong() async {
        let service = FakeService { question, _ in
            question.body.contains("response_format") && question.body.contains("reasoning_effort") ? .init(status: 400, body: "{}") : Self.done
        }
        let check = await check(service, service.access(options: ModelOptions(effort: .low)))
        // The user has asked for the effort, and nobody for the form.
        #expect(check.problem == nil && check.traits?.without == [.form])
        #expect(service.questions.count <= 8)
    }

    @Test func ollamaKnowsItsModels() async {
        let service = FakeService { question, _ in
            question.path == "/api/show"
                ? .init(body: #"{"capabilities":["completion","thinking"],"thinking":{"values":[false,true]}}"#) : Self.done
        }
        let check = await check(service, service.access(.ollama, model: "gemma4", key: ""))
        #expect(check.traits == ModelTraits(sees: false, efforts: [.off, .on]))
        #expect(service.questions.map(\.path) == ["/api/show", "/v1/chat/completions"])
        #expect(!service.questions[1].body.contains("image/jpeg"))
    }

    @Test func tellsThatThereIsNoSuchModel() async {
        let service = FakeService { _, _ in .init(status: 404, body: #"{"error":{"code":"model_not_found"}}"#) }
        #expect(await check(service, service.access()) == ModelCheck(problem: .unknownModel))
    }
}
