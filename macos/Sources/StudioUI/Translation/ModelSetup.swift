import Foundation
import Observation
import ScreenshotKit

/// Connects a service: asks the user for the consent, tries the key, has it kept, and gets the models to choose from.
@Observable
final class ModelSetup {
    enum State: Equatable {
        case idle, busy
        /// The service has answered, or the chosen model has translated something.
        case ready
        case failed(ModelProblem)
    }

    private(set) var state = State.idle
    private(set) var models: [ModelChoice] = []
    /// Of the address that is set. Nil until somebody has looked.
    private(set) var hasKey: Bool?
    /// What the user has typed. It only stays until the service has accepted it.
    var key = ""
    /// The user has to agree before anything may go to this computer.
    var asksAboutHost: String?

    @ObservationIgnored private let preferences: PreferenceModel
    @ObservationIgnored private let desk: any KeyDesk
    @ObservationIgnored private var work: Task<Void, Never>?

    init(preferences: PreferenceModel, desk: any KeyDesk) {
        self.preferences = preferences
        self.desk = desk
    }

    /// Nil when only this Mac translates.
    var service: ModelService? {
        switch preferences[Key.translateEngine] {
        case .system, .assistant: nil
        case .cloud: preferences[Key.cloudService]
        case .local: preferences[Key.localService]
        }
    }

    var access: ModelAccess? {
        guard let service else { return nil }
        let endpoint = preferences[Key.modelEndpoint(of: service)].trimmingCharacters(in: .whitespacesAndNewlines)
        return ModelAccess(service: service, endpoint: endpoint, model: preferences[Key.modelName(of: service)])
    }

    /// The user has agreed, and there is a key if one is needed.
    var isConnected: Bool {
        guard let access, let host = access.host, hasConsent(host, access) else { return false }
        return hasKey == true || !access.service.needsKey && (!access.model.isEmpty || !models.isEmpty)
    }

    /// Another service or another address. Shows what is known about it.
    func open() {
        work?.cancel()
        (state, models, hasKey, key, asksAboutHost) = (.idle, [], nil, "", nil)
        guard let access else { return }
        run { [self] in
            hasKey = (try? await desk.ask(KeyOrder(.look, access)))?.isKept ?? false
            if isConnected { await getModels(access) }
        }
    }

    func connect() {
        guard var access else { return }
        access.key = Self.clean(key)
        guard let host = access.host else { return state = .failed(.badAddress) }
        guard !access.key.isEmpty || hasKey == true || !access.service.needsKey else { return state = .failed(.noKey) }
        guard hasConsent(host, access) else { return asksAboutHost = host }
        run { [self, access] in await getModels(access) }
    }

    func agree() {
        guard let host = asksAboutHost else { return }
        asksAboutHost = nil
        ModelConsent(preferences.store).add(host)
        connect()
    }

    /// Has the chosen model translate a word.
    func test() {
        guard let access else { return }
        run { [self] in
            state = .busy
            let answer = try? await desk.ask(KeyOrder(.check, access))
            guard !Task.isCancelled else { return }
            state = Self.state(after: answer?.check)
        }
    }

    /// Takes back the consent as well.
    func disconnect() {
        guard let access, let host = access.host else { return }
        ModelConsent(preferences.store).remove(host)
        run { [self] in
            hasKey = (try? await desk.ask(KeyOrder(.forget, access)))?.isKept ?? hasKey
            (state, models) = (.idle, [])
        }
    }

    func choose(_ model: String) {
        guard let service else { return }
        preferences[Key.modelName(of: service)] = model.trimmingCharacters(in: .whitespacesAndNewlines)
        if case .failed = state { state = .idle }
    }

    /// For tests, which have to know when it is over.
    func settle() async { await work?.value }

    // MARK: Steps

    private func run(_ steps: @escaping () async -> Void) {
        work?.cancel()
        work = Task { await steps() }
    }

    /// Keeps the key as soon as the service has accepted it.
    private func getModels(_ access: ModelAccess) async {
        state = .busy
        var listing = access
        listing.model = ""
        let answer = try? await desk.ask(KeyOrder(.check, listing))
        guard !Task.isCancelled else { return }
        state = Self.state(after: answer?.check)
        guard state == .ready else { return }
        models = (answer?.check?.models ?? []).sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
        if !access.key.isEmpty {
            let kept = try? await desk.ask(KeyOrder(.keep, access))
            hasKey = kept?.isKept ?? false
            if hasKey == true { key = "" }
        }
        if access.model.isEmpty, let model = Self.suggestion(models) { choose(model.id) }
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
        let families = ["haiku", "flash", "mini", "luna", "turbo"]
        let small = models.filter { model in families.contains { model.id.localizedCaseInsensitiveContains($0) } }
        // The names of later versions come later.
        return small.last ?? models.first
    }
}
