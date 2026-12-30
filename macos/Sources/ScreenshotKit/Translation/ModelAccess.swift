import Foundation
import ScreenshotCore

/// A model and the way to it. The key is only ever in memory, and only for as long as the request takes.
public struct ModelAccess: Codable, Sendable, Equatable {
    public var service: ModelService
    public var `protocol`: ModelProtocol
    public var endpoint: String
    /// Without an identifier as long as none was chosen.
    public var model: ModelChoice
    public var options: ModelOptions
    /// Empty for a service that needs none.
    public var key: String

    public init(
        _ service: ModelService, _ protocol: ModelProtocol, endpoint: String, model: ModelChoice = .none, options: ModelOptions = ModelOptions(),
        key: String = ""
    ) {
        self.service = service
        self.protocol = `protocol`
        self.endpoint = endpoint
        self.model = model
        self.options = options
        self.key = key
    }

    /// The way that the preferences lead, without the key.
    public init(_ service: ModelService, _ preferences: Preferences) {
        let region = service.region(preferences), offered = service.protocols(in: region)
        let own = preferences[Key.modelEndpoint(of: service)].trimmingCharacters(in: .whitespacesAndNewlines)
        // An address of somebody else may tell what it speaks.
        let likely = service == .custom ? ModelProtocol(translationProtocol(address: own)) : offered[0]
        let wanted = preferences[Key.modelProtocol(of: service)].flatMap { offered.contains($0) ? $0 : nil } ?? likely
        let options = ModelOptions(
            effort: preferences[Key.modelEffort(of: service)], temperature: preferences[Key.modelTemperature(of: service)],
            limit: preferences[Key.modelLimit(of: service)], sendsPicture: preferences[Key.modelSeesPicture(of: service)],
            extras: preferences[Key.modelExtras(of: service)])
        self.init(
            service, wanted, endpoint: own.isEmpty ? service.endpoint(in: region, for: wanted) : own, model: preferences[Key.model(of: service)],
            options: options)
    }

    /// What the core needs to know to write a request.
    public var way: TranslationWay {
        TranslationWay(service: service.rawValue, protocol: `protocol`.core, endpoint: endpoint, model: model.id)
    }

    public var wishes: TranslationWishes {
        TranslationWishes(
            effort: options.effort?.core, efforts: model.traits.efforts?.map(\.core), temperature: options.temperature,
            limit: options.limit.map { UInt32(clamping: $0) }, extras: options.extras, without: model.traits.without.map(\.core))
    }

    /// The computer that gets everything, in small letters. Nil when the address is none.
    public var host: String? { Self.host(of: endpoint) }

    /// The computer and the program on it, such as `localhost:1234`. A key belongs to one of these.
    public var place: String? {
        guard let host else { return nil }
        return URLComponents(string: endpoint)?.port.map { "\(host):\($0)" } ?? host
    }

    /// Nothing leaves this Mac.
    public var isOnThisMac: Bool { host.map(Self.isThisMac) ?? false }

    public static func host(of endpoint: String) -> String? {
        guard let host = URLComponents(string: endpoint)?.host?.lowercased(), !host.isEmpty else { return nil }
        return host.trimmingCharacters(in: CharacterSet(charactersIn: "[]"))
    }

    /// Goes by the same names as the core, which refuses to reach anybody else without encryption.
    static func isThisMac(_ host: String) -> Bool {
        if host == "localhost" || host == "::1" { return true }
        let parts = host.split(separator: ".", omittingEmptySubsequences: false).map { UInt8($0) }
        return parts.count == 4 && parts[0] == 127 && !parts.contains(nil)
    }
}

/// The key must not get into a log by accident, whoever prints this or something around it.
extension ModelAccess: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    public var description: String { "ModelAccess(\(service.rawValue))" }
    public var debugDescription: String { description }
    public var customMirror: Mirror { Mirror(self, children: ["service": service.rawValue]) }
}

extension ModelService {
    /// Where the user has an account, as far as anybody knows.
    public func region(_ preferences: Preferences) -> ModelRegion {
        preferences[Key.modelRegion(of: self)].flatMap { regions.contains($0) ? $0 : nil } ?? .usual(for: self)
    }
}

/// A model that the user can choose, or has chosen.
public struct ModelChoice: Codable, Sendable, Hashable, Identifiable {
    /// None has been chosen yet.
    public static let none = ModelChoice(id: "")

    /// What a request needs.
    public var id: String
    /// What people read.
    public var name: String
    public var traits: ModelTraits

    public init(id: String, name: String? = nil, traits: ModelTraits = ModelTraits()) {
        self.id = id
        self.name = name ?? id
        self.traits = traits
    }

    public init(_ core: TranslationModel) { self.init(id: core.id, name: core.name, traits: ModelTraits(core.traits)) }

    public var isNone: Bool { id.isEmpty }
}

/// As a text in JSON, so that nobody has to ask the service again what the model can do.
extension ModelChoice: PreferenceValue {
    public static func read(_ object: Any) -> ModelChoice? {
        (object as? String).flatMap { try? JSONDecoder().decode(ModelChoice.self, from: Data($0.utf8)) }
    }

    public var stored: Any? {
        guard !isNone, let data = try? JSONEncoder().encode(self) else { return nil }
        return String(decoding: data, as: UTF8.self)
    }
}

/// Why a model has not translated anything, or not everything. Never contains any text of the answer.
public enum ModelProblem: Codable, Sendable, Equatable {
    /// The address is none, or not one that anything may be sent to.
    case badAddress
    /// There is no key for this address.
    case noKey
    case badKey
    /// The account is out of money, or has reached a limit that its owner has set.
    case noCredit
    /// Seconds to wait, if the service says so.
    case tooManyRequests(seconds: Int?)
    case unknownModel
    case overloaded
    case tooLarge
    case refused
    /// There was an answer, but no translation in it.
    case noAnswer
    /// Nobody answers at the address, or there is no network.
    case unreachable
    /// Only for assistants: it is not installed, nobody is signed in to it, or its version is too old or too new to be sure that it
    /// does nothing but translate.
    case missing, signedOut, tooOld, strange
    case other(status: Int)
}

/// What became of the attempt to reach a service.
public struct ModelCheck: Codable, Sendable, Equatable {
    /// Empty when the service does not say, or when there was a problem.
    public var models: [ModelChoice]
    /// Nil when everything is fine.
    public var problem: ModelProblem?
    /// What the attempt has shown about the chosen model.
    public var traits: ModelTraits?
    /// How long the model needed for a few words.
    public var seconds: Double?

    public init(models: [ModelChoice] = [], problem: ModelProblem? = nil, traits: ModelTraits? = nil, seconds: Double? = nil) {
        self.models = models
        self.problem = problem
        self.traits = traits
        self.seconds = seconds
    }
}
