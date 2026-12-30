import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import StudioUI

/// Plays the main program, with a keychain in memory.
nonisolated final class ScriptedDesk: KeyDesk {
    private struct State {
        var keys: [String: String] = [:]
        var orders: [KeyOrder] = []
    }

    private let state = Mutex(State())
    private let check: @Sendable (ModelAccess) -> ModelCheck

    init(_ check: @escaping @Sendable (ModelAccess) -> ModelCheck = { _ in ModelCheck(models: [.init(id: "large", name: "Large"), .init(id: "small-flash", name: "Small")]) }) {
        self.check = check
    }

    var orders: [KeyOrder] { state.withLock { $0.orders } }
    var keys: [String: String] { state.withLock { $0.keys } }

    func ask(_ order: KeyOrder) async throws -> KeyAnswer {
        state.withLock { state in
            state.orders.append(order)
            let place = order.access.place ?? ""
            switch order.action {
            case .look: break
            case .keep: state.keys[place] = order.access.key
            case .forget: state.keys[place] = nil
            case .check: return KeyAnswer(isKept: state.keys[place] != nil, check: check(order.access))
            }
            return KeyAnswer(isKept: state.keys[place] != nil)
        }
    }
}

struct ModelSetupTests {
    private let preferences = TemporaryPreferences()

    private func makeSetup(_ desk: ScriptedDesk, _ engine: TranslationEngine = .cloud) -> ModelSetup {
        preferences.model[Key.translateEngine] = engine
        return ModelSetup(preferences: preferences.model, desk: desk)
    }

    @Test func nothingLeavesBeforeTheUserAgrees() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        setup.open()
        await setup.settle()
        #expect(!setup.isConnected && setup.hasKey == false)
        setup.key = "  \"sk-1\"\n"
        setup.connect()
        await setup.settle()
        #expect(setup.asksAboutHost == "api.openai.com")
        #expect(desk.orders.map(\.action) == [.look])
        setup.agree()
        await setup.settle()
        #expect(setup.isConnected && setup.state == .ready && setup.key.isEmpty)
        #expect(desk.keys == ["api.openai.com": "sk-1"])
        // A small and fast one, unless the user wants another.
        #expect(preferences.model[Key.modelName(of: .openAI)] == "small-flash")
    }

    @Test func aWrongKeyIsNotKept() async {
        let desk = ScriptedDesk { _ in ModelCheck(problem: .badKey) }, setup = makeSetup(desk)
        ModelConsent(preferences.store).add("api.openai.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        #expect(setup.state == .failed(.badKey) && !setup.isConnected)
        #expect(desk.keys.isEmpty && setup.key == "sk-1")
    }

    @Test func anotherAddressNeedsAnotherAgreementAndAnotherKey() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        ModelConsent(preferences.store).add("api.openai.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        #expect(setup.isConnected)
        preferences.model[Key.modelEndpoint(of: .openAI)] = "https://elsewhere.example/v1"
        setup.open()
        await setup.settle()
        #expect(!setup.isConnected && setup.hasKey == false && setup.models.isEmpty)
    }

    @Test func aModelOnThisMacNeedsNeither() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk, .local)
        setup.open()
        await setup.settle()
        #expect(!setup.isConnected)
        setup.connect()
        await setup.settle()
        #expect(setup.asksAboutHost == nil && setup.isConnected && setup.state == .ready)
        #expect(desk.keys.isEmpty)
        #expect(preferences.model[Key.modelName(of: .ollama)] == "small-flash")
    }

    @Test func anAddressThatIsNoneIsRefusedAtOnce() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        preferences.model[Key.cloudService] = .custom
        preferences.model[Key.modelEndpoint(of: .custom)] = "nonsense"
        setup.connect()
        await setup.settle()
        #expect(setup.state == .failed(.badAddress) && desk.orders.isEmpty)
    }

    @Test func disconnectingTakesEverythingBack() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        ModelConsent(preferences.store).add("api.openai.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        setup.disconnect()
        await setup.settle()
        #expect(!setup.isConnected && desk.keys.isEmpty && !ModelConsent(preferences.store).includes("api.openai.com"))
    }

    @Test func aTestAsksForTheChosenModel() async {
        let desk = ScriptedDesk { $0.model == "gone" ? ModelCheck(problem: .unknownModel) : ModelCheck() }, setup = makeSetup(desk, .local)
        setup.choose(" gone ")
        setup.test()
        await setup.settle()
        #expect(setup.state == .failed(.unknownModel))
        setup.choose("there")
        #expect(setup.state == .idle)
        setup.test()
        await setup.settle()
        #expect(setup.state == .ready && desk.orders.last?.access.model == "there")
    }

    @Test func suggestsAModelThatIsFast() {
        func choice(_ ids: String...) -> String? { ModelSetup.suggestion(ids.map { ModelChoice(id: $0, name: $0) })?.id }
        #expect(choice("claude-haiku-4-5", "claude-haiku-5-5", "claude-opus-5-6") == "claude-haiku-5-5")
        #expect(choice("a", "b") == "a")
        #expect(choice() == nil)
    }
}
