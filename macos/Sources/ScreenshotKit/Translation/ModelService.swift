import Foundation
import ScreenshotCore

/// Where models that translate can be asked. The core knows all there is to know about each of them.
public struct ModelService: RawRepresentable, Hashable, Codable, Sendable, PreferenceValue {
    public static let all = translationServices().map { ModelService($0.id) }
    public static let cloud = all.filter { !$0.isLocal }
    /// Programs on this Mac.
    public static let local = all.filter(\.isLocal)

    public static let openAI = ModelService("openai")
    public static let anthropic = ModelService("anthropic")
    public static let gemini = ModelService("gemini")
    public static let deepSeek = ModelService("deepseek")
    public static let kimi = ModelService("kimi")
    public static let openRouter = ModelService("openrouter")
    /// Any other one, at an address that the user gives.
    public static let custom = ModelService("custom")
    public static let ollama = ModelService("ollama")
    public static let lmStudio = ModelService("lmstudio")

    private static let facts = Dictionary(uniqueKeysWithValues: translationServices().map { ($0.id, $0) })

    public let rawValue: String

    public init?(rawValue: String) {
        guard Self.facts[rawValue] != nil else { return nil }
        self.rawValue = rawValue
    }

    private init(_ known: String) { rawValue = known }

    private var facts: TranslationService { Self.facts[rawValue]! }

    /// The same in every language. Nil for `custom`.
    public var name: String? { facts.name.isEmpty ? nil : facts.name }

    public var isLocal: Bool { facts.isLocal }

    /// Whether nobody gets an answer without a key. Those that the user runs on a computer of their own may do without.
    public var needsKey: Bool { facts.needsKey }

    /// In the order to offer them. More than one only if keys of one do not work in another.
    public var regions: [ModelRegion] { facts.sites.map { ModelRegion($0.region) } }

    /// The languages that it understands, the usual one first.
    public func protocols(in region: ModelRegion) -> [ModelProtocol] { site(region).lines.map { ModelProtocol($0.protocol) } }

    /// Its address, empty for `custom`.
    public func endpoint(in region: ModelRegion, for wanted: ModelProtocol) -> String {
        let lines = site(region).lines
        return (lines.first { ModelProtocol($0.protocol) == wanted } ?? lines[0]).endpoint
    }

    /// Where people get a key.
    public func keyPage(in region: ModelRegion) -> URL? { URL(string: site(region).keyPage) }

    private func site(_ region: ModelRegion) -> TranslationSite { facts.sites.first { ModelRegion($0.region) == region } ?? facts.sites[0] }
}

/// The language in which a service is spoken to.
public enum ModelProtocol: String, CaseIterable, Codable, PreferenceValue {
    /// Chat Completions of OpenAI, which nearly every service understands.
    case chat
    /// Responses, the newer one of OpenAI.
    case responses
    /// Messages of Anthropic.
    case messages
    /// Interactions of Google.
    case interactions

    public init(_ core: TranslationProtocol) {
        self = switch core {
        case .chat: .chat
        case .responses: .responses
        case .messages: .messages
        case .interactions: .interactions
        }
    }

    public var core: TranslationProtocol {
        switch self {
        case .chat: .chat
        case .responses: .responses
        case .messages: .messages
        case .interactions: .interactions
        }
    }
}

/// Where a service is run.
public enum ModelRegion: String, CaseIterable, Codable, PreferenceValue {
    case world, china
    case unitedStates = "us"

    init(_ core: TranslationRegion) {
        self = switch core {
        case .world: .world
        case .china: .china
        case .unitedStates: .unitedStates
        }
    }

    /// Where the user most likely has an account.
    public static func usual(for service: ModelService, country: Locale.Region? = Locale.current.region) -> ModelRegion {
        let wanted: ModelRegion = country == .chinaMainland ? .china : country == .unitedStates ? .unitedStates : .world
        return service.regions.contains(wanted) ? wanted : service.regions[0]
    }
}
