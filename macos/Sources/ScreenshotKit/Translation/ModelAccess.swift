import Foundation
import ScreenshotCore

/// Where models that translate can be asked. They differ in their address and in the way they are spoken to.
public enum ModelService: String, CaseIterable, Codable, PreferenceValue {
    case openAI = "openai"
    case anthropic
    case gemini
    case deepSeek = "deepseek"
    case qwen
    /// Any other one that is compatible with OpenAI, at an address that the user gives.
    case custom
    /// Programs on this Mac. Both are compatible with OpenAI.
    case ollama
    case lmStudio = "lmstudio"

    public static let cloud: [ModelService] = [.openAI, .anthropic, .gemini, .deepSeek, .qwen, .custom]
    public static let local: [ModelService] = [.ollama, .lmStudio]

    /// The same in every language. Nil for `custom`.
    public var name: String? {
        switch self {
        case .openAI: "OpenAI"
        case .anthropic: "Anthropic"
        case .gemini: "Google Gemini"
        case .deepSeek: "DeepSeek"
        case .qwen: "Qwen"
        case .custom: nil
        case .ollama: "Ollama"
        case .lmStudio: "LM Studio"
        }
    }

    /// The address unless the user has changed it. Empty for `custom`.
    public var usualEndpoint: String {
        switch self {
        case .openAI: defaultTranslationEndpoint(provider: .openAi)
        case .anthropic: defaultTranslationEndpoint(provider: .anthropic)
        case .gemini: defaultTranslationEndpoint(provider: .gemini)
        case .deepSeek: "https://api.deepseek.com/v1"
        case .qwen: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1"
        case .custom: ""
        case .ollama: "http://localhost:11434/v1"
        case .lmStudio: "http://localhost:1234/v1"
        }
    }

    public var provider: TranslationProvider {
        switch self {
        case .anthropic: .anthropic
        case .gemini: .gemini
        default: .openAi
        }
    }

    /// Whether nobody gets an answer without a key. Those that the user runs on a computer of their own may do without.
    public var needsKey: Bool { self != .custom && !Self.local.contains(self) }
}

/// A model and the way to it. The key is only ever in memory, and only for as long as the request takes.
public struct ModelAccess: Codable, Sendable, Equatable {
    public var service: ModelService
    public var endpoint: String
    /// Empty as long as none was chosen.
    public var model: String
    /// Empty for a service that needs none.
    public var key: String

    public init(service: ModelService, endpoint: String, model: String, key: String = "") {
        self.service = service
        self.endpoint = endpoint
        self.model = model
        self.key = key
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

/// A model that the user can choose.
public struct ModelChoice: Codable, Sendable, Hashable, Identifiable {
    /// What a request needs.
    public var id: String
    /// What people read.
    public var name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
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

    public init(models: [ModelChoice] = [], problem: ModelProblem? = nil) {
        self.models = models
        self.problem = problem
    }
}
