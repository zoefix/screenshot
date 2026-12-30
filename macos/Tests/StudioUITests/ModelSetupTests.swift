import AppKit
import ScreenshotKit
import SwiftUI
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
    /// How long a service takes for its answer.
    private let delay: Duration
    /// Whether the keychain deletes what it is told to.
    private let forgets: Bool

    init(delay: Duration = .zero, forgets: Bool = true, _ check: @escaping @Sendable (ModelAccess) -> ModelCheck = { _ in ModelCheck(models: [.init(id: "large"), .init(id: "small-flash", name: "Small", traits: ModelTraits(sees: true, efforts: [.off, .low]))]) }) {
        self.check = check
        self.delay = delay
        self.forgets = forgets
    }

    var orders: [KeyOrder] { state.withLock { $0.orders } }
    var keys: [String: String] { state.withLock { $0.keys } }

    func ask(_ order: KeyOrder) async throws -> KeyAnswer {
        if order.action == .check, delay > .zero { try await Task.sleep(for: delay) }
        return state.withLock { state in
            state.orders.append(order)
            let place = order.access.place ?? ""
            switch order.action {
            case .look: break
            case .keep: state.keys[place] = order.access.key
            case .forget: if forgets { state.keys[place] = nil }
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
        #expect(setup.choice.id == "small-flash" && setup.efforts == [.off, .low])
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
        #expect(setup.choice.id == "small-flash")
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

    /// Without a key there is nothing but the model that could tell.
    @Test func aModelOnThisMacCanBeLeftAsWell() async {
        let setup = makeSetup(ScriptedDesk(), .local)
        setup.connect()
        await setup.settle()
        #expect(setup.isConnected)
        setup.disconnect()
        await setup.settle()
        #expect(!setup.isConnected && setup.choice.isNone)
    }

    @Test func aWrongKeyCanBeReplaced() async {
        let desk = ScriptedDesk { $0.key == "sk-2" ? ModelCheck(models: [.init(id: "a")]) : ModelCheck(problem: .badKey) }, setup = makeSetup(desk)
        preferences.model[Key.cloudService] = .custom
        preferences.model[Key.modelEndpoint(of: .custom)] = "https://example.com/v1"
        preferences.model[Key.model(of: .custom)] = ModelChoice(id: "chosen")
        ModelConsent(preferences.store).add("example.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        #expect(setup.state == .failed(.badKey) && !setup.isConnected)
        setup.key = "sk-2"
        setup.connect()
        await setup.settle()
        #expect(setup.isConnected && setup.state == .ready)
    }

    /// Clicking on a button does not take the focus away from a field.
    @Test func whatIsTypedCountsWithoutTheReturnKey() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        preferences.model[Key.cloudService] = .custom
        ModelConsent(preferences.store).add("example.com")
        setup.open()
        await setup.settle()
        let model = preferences.model
        setup.draft = { model[Key.modelEndpoint(of: .custom)] = "https://example.com/v1" }
        setup.key = "sk-1"
        setup.connect()
        // The view notices that there is another address.
        setup.open()
        await setup.settle()
        #expect(setup.isConnected && setup.draft == nil && setup.hasOwnAddress && desk.keys == ["example.com": "sk-1"])
    }

    /// Nobody has agreed yet to an address that was typed a moment ago.
    @Test func theQuestionAboutANewAddressStays() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk), model = preferences.model
        model[Key.cloudService] = .custom
        setup.open()
        await setup.settle()
        setup.key = "sk-1"
        setup.draft = { model[Key.modelEndpoint(of: .custom)] = "https://example.com/v1" }
        setup.connect()
        // The view notices that there is another address.
        setup.open()
        await setup.settle()
        #expect(setup.asksAboutHost == "example.com" && setup.key == "sk-1" && !setup.isConnected)
        setup.agree()
        await setup.settle()
        #expect(setup.isConnected && desk.keys == ["example.com": "sk-1"])
        // What is wrong with an address stays as well.
        setup.draft = { model[Key.modelEndpoint(of: .custom)] = "nonsense" }
        setup.connect()
        setup.open()
        await setup.settle()
        #expect(setup.state == .failed(.badAddress))
    }

    @Test func aDraftBelongsToItsService() async {
        let setup = makeSetup(ScriptedDesk(), .local), model = preferences.model
        setup.open()
        await setup.settle()
        setup.draft = { setup.change(Key.modelLimit, to: 5_000, about: .limit) }
        model[Key.localService] = .lmStudio
        setup.open()
        setup.connect()
        await setup.settle()
        #expect(setup.isConnected && setup.draft == nil && model[Key.modelLimit(of: .lmStudio)] == nil)
        // Another protocol is no other service: whoever is still typing the address goes on with that.
        model[Key.translateEngine] = .cloud
        model[Key.cloudService] = .custom
        setup.open()
        setup.draft = { model[Key.modelEndpoint(of: .custom)] = "https://example.com/v1" }
        model[Key.modelProtocol(of: .custom)] = .messages
        setup.open()
        setup.connect()
        #expect(setup.hasOwnAddress && setup.asksAboutHost == "example.com")
    }

    /// Ollama is there, but nobody has got a model for it yet.
    @Test func aServiceWithoutModelsIsConnectedAllTheSame() async {
        let desk = ScriptedDesk { _ in ModelCheck() }, setup = makeSetup(desk, .local)
        setup.open()
        await setup.settle()
        #expect(!setup.isConnected && !setup.lacksModels)
        setup.connect()
        await setup.settle()
        #expect(setup.isConnected && setup.state == .ready && setup.lacksModels)
        // The name of one is enough.
        setup.choose(named: "gemma")
        #expect(setup.choice.id == "gemma" && !setup.lacksModels)
        setup.disconnect()
        await setup.settle()
        #expect(!setup.isConnected && setup.state == .idle)
    }

    /// Among the services that may receive captures, only the consent is taken back.
    @Test func aKeyThatIsKeptIsEnough() async {
        let setup = makeSetup(ScriptedDesk()), consent = ModelConsent(preferences.store)
        consent.add("api.openai.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        consent.remove("api.openai.com")
        #expect(!setup.isConnected && setup.key.isEmpty && setup.canConnect)
        setup.connect()
        setup.agree()
        await setup.settle()
        #expect(setup.isConnected && setup.state == .ready)
    }

    @Test func aKeyThatCannotBeDeletedIsNoSecret() async {
        let setup = makeSetup(ScriptedDesk(forgets: false))
        ModelConsent(preferences.store).add("api.openai.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        setup.disconnect()
        await setup.settle()
        #expect(!setup.isConnected && setup.state == .undeleted && setup.canConnect)
        // The user has looked at another pane.
        setup.open()
        await setup.settle()
        #expect(setup.state == .undeleted)
    }

    /// Somebody has pasted something else than a key.
    @Test func aKeyThatIsFarTooLongGoesNowhere() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        ModelConsent(preferences.store).add("api.openai.com")
        setup.key = String(repeating: "k", count: 4_097)
        setup.connect()
        await setup.settle()
        #expect(setup.state == .failed(.badKey) && desk.orders.isEmpty)
        setup.key = " " + String(repeating: "k", count: 4_096) + "\n"
        setup.connect()
        await setup.settle()
        #expect(setup.state == .ready && setup.isConnected)
    }

    /// The answer is about something that nobody sees any more.
    @Test func whateverChangesMeanwhileIsNotTested() async throws {
        let desk = ScriptedDesk(delay: .milliseconds(80)) { _ in ModelCheck(traits: ModelTraits(without: [.temperature]), seconds: 1.5) }
        let setup = makeSetup(desk, .local)
        for change in [{ setup.choose(named: "other") }, { setup.change(Key.modelTemperature, to: 0.3, about: .temperature) }] {
            setup.choose(named: "first")
            setup.test()
            try await Task.sleep(for: .milliseconds(20))
            change()
            await setup.settle()
            #expect(setup.state == .idle && setup.seconds == nil && setup.choice.traits.without.isEmpty)
        }
    }

    @Test func aTestAsksForTheChosenModel() async {
        let desk = ScriptedDesk { $0.model.id == "gone" ? ModelCheck(problem: .unknownModel) : ModelCheck(traits: ModelTraits(without: [.image]), seconds: 1.5) }
        let setup = makeSetup(desk, .local)
        setup.choose(named: " gone ")
        setup.test()
        await setup.settle()
        #expect(setup.state == .failed(.unknownModel) && setup.seconds == nil)
        setup.choose(named: "there")
        #expect(setup.state == .idle)
        setup.test()
        await setup.settle()
        #expect(setup.state == .ready && desk.orders.last?.access.model.id == "there")
        // What was found out is there for the next translation.
        #expect(setup.seconds == 1.5 && setup.choice.traits.without == [.image])
        setup.change(Key.modelSeesPicture, to: true, about: .image)
        #expect(setup.choice.traits.without.isEmpty && setup.seconds == nil)
    }

    @Test func anotherModelIsNotAskedForWhatItCannotDo() {
        let setup = makeSetup(ScriptedDesk(), .local)
        setup.choose(ModelChoice(id: "one", traits: ModelTraits(efforts: [.low, .high, .max])))
        setup.change(Key.modelEffort, to: .max, about: .effort)
        #expect(setup.effort == .max)
        setup.choose(ModelChoice(id: "two", traits: ModelTraits(efforts: [.off, .on])))
        #expect(setup.effort == nil && setup.efforts == [.off, .on] && preferences.model[Key.modelEffort(of: .ollama)] == nil)
        setup.choose(ModelChoice(id: "three", traits: ModelTraits(efforts: [])))
        #expect(setup.efforts.isEmpty)
        // Nobody knows anything about this one, and the name of the other one is enough.
        setup.change(Key.modelEffort, to: .on, about: .effort)
        setup.choose(named: "something-new")
        #expect(preferences.model[Key.modelEffort(of: .ollama)] == nil)
        #expect(setup.choice.traits == ModelTraits() && setup.efforts == [.off, .low, .medium, .high])
        setup.choose(named: "deepseek-flash")
        #expect(setup.efforts == [.off, .low, .high, .max] && setup.choice.traits.sees == true)
    }

    @Test func theListRemembersWhatTheModelRefuses() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk, .local)
        setup.choose(ModelChoice(id: "small-flash", traits: ModelTraits(without: [.temperature])))
        setup.connect()
        await setup.settle()
        #expect(setup.choice == ModelChoice(id: "small-flash", name: "Small", traits: ModelTraits(sees: true, efforts: [.off, .low], without: [.temperature])))
    }

    /// The list of Ollama only has names, and a test has found out more than that.
    @Test func aListThatSaysLessTakesNothingAway() async {
        let desk = ScriptedDesk { $0.model.isNone ? ModelCheck(models: [.init(id: "gemma")]) : ModelCheck(traits: ModelTraits(sees: false, efforts: [.off, .on]), seconds: 1) }
        let setup = makeSetup(desk, .local)
        setup.choose(ModelChoice(id: "gemma"))
        setup.test()
        await setup.settle()
        setup.change(Key.modelEffort, to: .on, about: .effort)
        setup.refresh()
        await setup.settle()
        #expect(setup.models.map(\.id) == ["gemma"] && setup.choice.traits == ModelTraits(sees: false, efforts: [.off, .on]) && setup.effort == .on)
    }

    @Test func anotherProtocolIsAskedAgain() async {
        let desk = ScriptedDesk(), setup = makeSetup(desk)
        preferences.model[Key.cloudService] = .deepSeek
        preferences.model[Key.modelProtocol(of: .deepSeek)] = .messages
        ModelConsent(preferences.store).add("api.deepseek.com")
        setup.key = "sk-1"
        setup.connect()
        await setup.settle()
        #expect(setup.isConnected && desk.orders.last?.access.protocol == .messages)
        // The same company, and the same key.
        preferences.model[Key.modelProtocol(of: .deepSeek)] = nil
        setup.open()
        await setup.settle()
        #expect(setup.isConnected && setup.state == .ready && desk.orders.last?.access.endpoint == "https://api.deepseek.com/v1")
    }

    @Test func suggestsAModelThatIsFast() {
        func choice(_ ids: String...) -> String? { ModelSetup.suggestion(ids.map { ModelChoice(id: $0) })?.id }
        #expect(choice("claude-opus-5-6", "claude-haiku-5-5", "claude-haiku-4-5") == "claude-haiku-5-5")
        #expect(choice("a", "b") == "a")
        #expect(choice() == nil)
    }
}

struct ModelBrowserTests {
    private let models = [ModelChoice(id: "openai/gpt-5.4-mini", name: "GPT-5.4 mini"), ModelChoice(id: "openai/gpt-6-luna", name: "GPT-6 Luna")]

    @Test func findsModelsHoweverTheyAreWritten() {
        func found(_ search: String) -> [String] { ModelBrowser.found(search, in: models).map(\.name) }
        #expect(found("") == ["GPT-5.4 mini", "GPT-6 Luna"] && found("gpt54") == ["GPT-5.4 mini"])
        #expect(found("LUNA  gpt") == ["GPT-6 Luna"] && found("openai/gpt-6") == ["GPT-6 Luna"] && found("-") == found(""))
        #expect(found("claude").isEmpty)
    }

    /// The field has the focus all the time, and the keys still go through the list.
    @Test func theKeysReachEveryModel() async throws {
        let preferences = TemporaryPreferences(), desk = ScriptedDesk { _ in ModelCheck(models: ["one", "two", "three"].map { ModelChoice(id: $0) }) }
        preferences.model[Key.translateEngine] = .local
        let setup = ModelSetup(preferences: preferences.model, desk: desk)
        setup.connect()
        await setup.settle()
        setup.choose(ModelChoice(id: "one"))
        var closed = 0
        let window = KeyWindow(contentRect: CGRect(x: -3000, y: 0, width: 340, height: 300), styleMask: .titled, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: ModelBrowser(setup: setup) { closed += 1 })
        window.makeKeyAndOrderFront(nil)
        defer { window.close() }
        func press(_ code: UInt16, _ letters: String) async throws {
            for kind in [NSEvent.EventType.keyDown, .keyUp] {
                let event = NSEvent.keyEvent(
                    with: kind, location: .zero, modifierFlags: code > 120 ? [.function, .numericPad] : [], timestamp: ProcessInfo.processInfo.systemUptime,
                    windowNumber: window.windowNumber, context: nil, characters: letters, charactersIgnoringModifiers: letters, isARepeat: false, keyCode: code)
                window.sendEvent(try #require(event))
            }
            try await Task.sleep(for: .milliseconds(120))
        }
        for _ in 0..<40 where !(window.firstResponder is NSTextView) { try await Task.sleep(for: .milliseconds(50)) }
        #expect(window.firstResponder is NSTextView, "the field can be typed into at once")
        let down = "\u{F701}", up = "\u{F700}"
        try await press(125, down)
        try await press(125, down)
        try await press(126, up)
        try await press(36, "\r")
        #expect(setup.choice.id == "two" && closed == 1)
        // A name that is not in the list comes last.
        for letter in ["t", "h"] { try await press(letter == "t" ? 17 : 4, letter) }
        try await press(125, down)
        try await press(36, "\r")
        #expect(setup.choice.id == "th" && closed == 2)
    }

    @Test func anyNameCanBeUsed() {
        #expect(ModelBrowser.other(" my-model ", in: models) == "my-model")
        #expect(ModelBrowser.other("openai/gpt-6-luna", in: models) == nil)
        #expect(ModelBrowser.other("two words", in: models) == nil && ModelBrowser.other("  ", in: models) == nil)
    }
}

/// Tests have no app in front, but a window that gets keys all the same.
private final class KeyWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var isKeyWindow: Bool { true }
}
