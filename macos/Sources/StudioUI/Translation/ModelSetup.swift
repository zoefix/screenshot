import Foundation
import Observation
import ScreenshotCore
import ScreenshotKit

/// Connects a service: asks the user for the consent, tries the key, has it kept, and gets the models to choose from.
@Observable
final class ModelSetup {
    enum State: Equatable {
        case idle, busy
        /// The service has answered, or the chosen model has translated something.
        case ready
        case failed(ModelProblem)
        /// The keychain has not deleted the key.
        case undeleted
    }

    /// For a model that nobody knows anything about. What it does not accept shows a test.
    private static let usualEfforts: [ModelEffort] = [.off, .low, .medium, .high]
    /// In bytes. The reader takes no more, and a pipe would wait forever for somebody to read far longer ones.
    private static let longestKey = 4_096

    private(set) var state = State.idle
    /// The youngest ones first, as far as the service says how old they are.
    private(set) var models: [ModelChoice] = []
    /// The service has said which ones there are, even if there are none.
    private(set) var hasAnswered = false
    /// Of the address that is set. Nil until somebody has looked.
    private(set) var hasKey: Bool?
    /// How long the chosen model has needed for a few words. Nil until it was tested.
    private(set) var seconds: Double?
    /// What the user has typed. It only stays until the service has accepted it.
    var key = ""
    /// The user has to agree before anything may go to this computer.
    var asksAboutHost: String?
    /// Stores what the user has typed into another field without finishing it. Whoever clicks on a button is done with it.
    @ObservationIgnored var draft: (() -> Void)?

    @ObservationIgnored private let preferences: PreferenceModel
    @ObservationIgnored private let desk: any KeyDesk
    @ObservationIgnored private var work: Task<Void, Never>?
    /// The user waits for what comes of it, unlike when the settings have only been opened.
    @ObservationIgnored private var isAwaited = false
    /// The address that everything here is about.
    @ObservationIgnored private var place: Place?

    /// Whatever leads somewhere else than before.
    struct Place: Hashable {
        let service: ModelService, `protocol`: ModelProtocol, endpoint: String

        init(_ access: ModelAccess) { (service, `protocol`, endpoint) = (access.service, access.protocol, access.endpoint) }
    }

    init(preferences: PreferenceModel, desk: any KeyDesk) {
        self.preferences = preferences
        self.desk = desk
    }

    // MARK: What there is

    /// Nil when only this Mac translates.
    var service: ModelService? {
        switch preferences[Key.translateEngine] {
        case .system, .assistant: nil
        case .cloud: preferences[Key.cloudService]
        case .local: preferences[Key.localService]
        }
    }

    var access: ModelAccess? { service.map { ModelAccess($0, preferences.store) } }

    var region: ModelRegion { service?.region(preferences.store) ?? .world }

    /// The user has agreed, and there is a key if one is needed.
    var isConnected: Bool {
        guard let access, let host = access.host, hasConsent(host, access) else { return false }
        // The user needs the field to put in another one.
        if state == .failed(.badKey) || state == .failed(.noKey) { return false }
        return hasKey == true || !access.service.needsKey && (!access.model.isNone || hasAnswered)
    }

    /// A key was typed or is kept, or nobody asks for one.
    var canConnect: Bool { state != .busy && (!key.isEmpty || hasKey == true || service?.needsKey == false) }

    /// Nothing can be translated yet, and there is nothing to choose from either.
    var lacksModels: Bool { hasAnswered && models.isEmpty && choice.isNone }

    /// The user has set another address than the usual one.
    var hasOwnAddress: Bool { service.map { !preferences[Key.modelEndpoint(of: $0)].isEmpty } ?? false }

    var choice: ModelChoice { service.map { preferences[Key.model(of: $0)] } ?? .none }

    /// How long the chosen model can be asked to think. Empty if there is no choice.
    var efforts: [ModelEffort] { choice.traits.efforts ?? Self.usualEfforts }

    /// Nil leaves it to the app.
    var effort: ModelEffort? { service.flatMap { preferences[Key.modelEffort(of: $0)] }.flatMap { efforts.contains($0) ? $0 : nil } }

    // MARK: Connecting

    /// Another service or another address. Shows what is known about it.
    func open() {
        let now = access.map(Place.init)
        // Whoever has connected this very address goes on with that.
        if now == place, state == .busy || state == .ready { return }
        // What was typed and said belongs to its address, and the view may notice only now that `connect` has gone there.
        if now != place { (key, asksAboutHost) = ("", nil) }
        if now?.service != place?.service { draft = nil }
        move(to: now)
        isAwaited = false
        guard let access else { return }
        run { [self] in
            let isKept = (try? await desk.ask(KeyOrder(.look, access)))?.isKept ?? false
            guard !Task.isCancelled else { return }
            hasKey = isKept
            if state == .undeleted, !isKept { state = .idle }
            if isConnected { await getModels(access) }
        }
    }

    func connect() {
        keepDraft()
        guard var access else { return }
        let now = Place(access)
        if now != place { move(to: now) }
        isAwaited = true
        access.key = Self.clean(key)
        guard let host = access.host else { return fail(.badAddress) }
        guard access.key.utf8.count <= Self.longestKey else { return fail(.badKey) }
        guard !access.key.isEmpty || hasKey != false || !access.service.needsKey else { return fail(.noKey) }
        guard hasConsent(host, access) else { return asksAboutHost = host }
        // From this moment on, or the view would begin all over when it notices the address.
        state = .busy
        run { [self, access] in await getModels(access) }
    }

    func agree() {
        guard let host = asksAboutHost else { return }
        asksAboutHost = nil
        ModelConsent(preferences.store).add(host)
        connect()
    }

    /// Looks whether there are new models.
    func refresh() {
        keepDraft()
        guard let access, isConnected else { return }
        isAwaited = true
        run { [self] in await getModels(access) }
    }

    /// Has the chosen model translate a word the way the user wants it.
    func test() {
        keepDraft()
        guard let access, let service else { return }
        isAwaited = true
        run { [self] in
            state = .busy
            let answer = try? await desk.ask(KeyOrder(.check, access))
            guard !Task.isCancelled else { return }
            // What it says is only true for what it was asked.
            guard self.access == access else { return state = .idle }
            state = Self.state(after: answer?.check)
            seconds = answer?.check?.seconds
            if let traits = answer?.check?.traits { preferences[Key.model(of: service)].traits = traits }
            tell()
        }
    }

    /// Takes back the consent as well.
    func disconnect() {
        guard let access, let host = access.host else { return }
        ModelConsent(preferences.store).remove(host)
        // Without a key, it is the model that makes a connection.
        if !access.service.needsKey { preferences[Key.model(of: access.service)] = .none }
        isAwaited = true
        run { [self] in
            let isKept = (try? await desk.ask(KeyOrder(.forget, access)))?.isKept
            guard !Task.isCancelled else { return }
            hasKey = isKept ?? hasKey
            state = hasKey == true ? .undeleted : .idle
            (models, hasAnswered, seconds) = ([], false, nil)
            tell()
        }
    }

    // MARK: Choosing

    func choose(_ model: ModelChoice) {
        guard let service else { return }
        preferences[Key.model(of: service)] = model
        // What the last one could do may be something that this one refuses, or that nobody can see any more.
        if let effort = preferences[Key.modelEffort(of: service)], !(model.traits.efforts ?? Self.usualEfforts).contains(effort) {
            preferences[Key.modelEffort(of: service)] = nil
        }
        changed()
    }

    /// A model that is not in the list. Its name may still say what it can do.
    func choose(named name: String) {
        guard var access else { return }
        let id = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if let known = models.first(where: { $0.id == id }) { return choose(known) }
        access.model = ModelChoice(id: id)
        choose(ModelChoice(id: id, traits: ModelTraits(translationTraits(way: access.way, body: Data()))))
    }

    /// Changes how the model works. Whatever it has refused before gets another chance with that.
    func change<Value>(_ key: (ModelService) -> PreferenceKey<Value>, to value: Value, about wish: ModelWish) {
        guard let service else { return }
        preferences[key(service)] = value
        if choice.traits.without.contains(wish) { preferences[Key.model(of: service)].traits.forget(wish) }
        changed()
    }

    /// For tests, which have to know when it is over.
    func settle() async { await work?.value }

    // MARK: Steps

    private func keepDraft() {
        draft?()
        draft = nil
    }

    /// Nothing is known there yet.
    private func move(to new: Place?) {
        work?.cancel()
        if new != place { state = .idle }
        (place, models, hasAnswered, hasKey, seconds) = (new, [], false, nil, nil)
    }

    /// What was found out about the model before does not hold any more.
    private func changed() {
        seconds = nil
        if case .failed = state { state = .idle }
    }

    private func fail(_ problem: ModelProblem) {
        state = .failed(problem)
        tell()
    }

    /// What has come of it, for those who do not see it.
    private func tell() {
        guard isAwaited, let service else { return }
        switch state {
        case .ready:
            let time = seconds.map { $0.formatted(.number.precision(.fractionLength(1))) }
            Announcement.say(time.map { L("translation.state.tested", $0) } ?? L("translation.state.ready"))
        case .failed(let problem): Announcement.say(problem.text(service))
        case .undeleted: Announcement.say(L("translation.problem.undeleted"))
        case .idle, .busy: break
        }
    }

    private func run(_ steps: @escaping () async -> Void) {
        work?.cancel()
        work = Task { await steps() }
    }

    /// Keeps the key as soon as the service has accepted it.
    private func getModels(_ access: ModelAccess) async {
        state = .busy
        var listing = access
        listing.model = .none
        let answer = try? await desk.ask(KeyOrder(.check, listing))
        guard !Task.isCancelled else { return }
        state = Self.state(after: answer?.check)
        hasKey = answer?.isKept ?? hasKey
        defer { tell() }
        guard state == .ready else { return }
        (models, hasAnswered) = (answer?.check?.models ?? [], true)
        if !access.key.isEmpty {
            let kept = try? await desk.ask(KeyOrder(.keep, access))
            hasKey = kept?.isKept ?? false
            if hasKey == true { key = "" }
        }
        if access.model.isNone {
            if let model = Self.suggestion(models) { choose(model) }
        } else if var model = models.first(where: { $0.id == access.model.id }) {
            // The service may know more about it by now, or less than an attempt has shown.
            let known = choice.id == model.id ? choice.traits : access.model.traits
            model.traits.without = known.without
            model.traits.sees = model.traits.sees ?? known.sees
            model.traits.efforts = model.traits.efforts ?? known.efforts
            if choice.id == model.id, model != choice { choose(model) }
        }
    }

    private func hasConsent(_ host: String, _ access: ModelAccess) -> Bool {
        access.isOnThisMac || ModelConsent(preferences.store).includes(host)
    }

    private static func state(after check: ModelCheck?) -> State {
        guard let check else { return .failed(.noAnswer) }
        return check.problem.map(State.failed) ?? .ready
    }

    /// Whoever copies a key often gets a line break or quotes with it.
    private static func clean(_ key: String) -> String {
        key.trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(CharacterSet(charactersIn: "\"'")))
    }

    /// The small and fast ones translate well enough, and cost a fraction. The user can choose any other.
    static func suggestion(_ models: [ModelChoice]) -> ModelChoice? {
        let families = ["flash", "haiku", "luna", "mini", "small", "turbo", "lite"]
        return models.first { model in families.contains { model.id.localizedCaseInsensitiveContains($0) } } ?? models.first
    }
}
