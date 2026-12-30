import Foundation
import ScreenshotCore

/// How long a model thinks before it answers, from the quickest to the most thorough one. No model knows all of them.
public enum ModelEffort: String, CaseIterable, Codable, PreferenceValue {
    case off
    /// For models that can only be told whether to think.
    case on
    case minimal, low, medium, high, xhigh, max

    public init(_ core: TranslationEffort) {
        self = switch core {
        case .off: .off
        case .on: .on
        case .minimal: .minimal
        case .low: .low
        case .medium: .medium
        case .high: .high
        case .xhigh: .xhigh
        case .max: .max
        }
    }

    public var core: TranslationEffort {
        switch self {
        case .off: .off
        case .on: .on
        case .minimal: .minimal
        case .low: .low
        case .medium: .medium
        case .high: .high
        case .xhigh: .xhigh
        case .max: .max
        }
    }
}

/// A part of a request that not every model, service or account accepts.
public enum ModelWish: String, CaseIterable, Codable, Sendable {
    case image
    /// That the answer has a certain form.
    case form
    case effort, temperature, limit, extras
    /// That the answer comes bit by bit.
    case stream

    public init(_ core: TranslationWish) {
        self = switch core {
        case .image: .image
        case .form: .form
        case .effort: .effort
        case .temperature: .temperature
        case .limit: .limit
        case .extras: .extras
        case .stream: .stream
        }
    }

    public var core: TranslationWish {
        switch self {
        case .image: .image
        case .form: .form
        case .effort: .effort
        case .temperature: .temperature
        case .limit: .limit
        case .extras: .extras
        case .stream: .stream
        }
    }
}

/// What a model can do, as far as its service has said or an attempt has shown.
public struct ModelTraits: Codable, Sendable, Hashable {
    /// It understands images. Nil if nobody knows.
    public var sees: Bool?
    /// How long it can be asked to think: nil if nobody knows, and empty if there is no choice.
    public var efforts: [ModelEffort]?
    /// What it has refused. In the order of `ModelWish`.
    public var without: [ModelWish]

    public init(sees: Bool? = nil, efforts: [ModelEffort]? = nil, without: [ModelWish] = []) {
        self.sees = sees
        self.efforts = efforts
        self.without = without
    }

    public init(_ core: TranslationTraits) { self.init(sees: core.sees, efforts: core.efforts?.map(ModelEffort.init)) }

    /// Whether there is any use in showing it the picture.
    public var maySee: Bool { sees != false && !without.contains(.image) }

    public mutating func refuse(_ wishes: some Collection<ModelWish>) {
        without = ModelWish.allCases.filter { without.contains($0) || wishes.contains($0) }
    }

    /// The user wants to try it once more, or has changed something about it.
    public mutating func forget(_ wish: ModelWish) { without.removeAll { $0 == wish } }
}

/// How the user wants a model to work. Whatever is nil is up to the app.
public struct ModelOptions: Codable, Sendable, Equatable {
    public static let temperatures = 0.0...2.0
    /// Tokens. Less is not enough for a full screen, and more does nobody offer.
    public static let limits = 1_000...1_000_000

    public var effort: ModelEffort?
    public var temperature: Double?
    /// The longest answer in tokens, thoughts included.
    public var limit: Int?
    /// The picture helps the model to understand what the texts are about.
    public var sendsPicture: Bool
    /// More fields for every request, as a JSON object.
    public var extras: String

    public init(effort: ModelEffort? = nil, temperature: Double? = nil, limit: Int? = nil, sendsPicture: Bool = true, extras: String = "") {
        self.effort = effort
        self.temperature = temperature
        self.limit = limit
        self.sendsPicture = sendsPicture
        self.extras = extras
    }
}
