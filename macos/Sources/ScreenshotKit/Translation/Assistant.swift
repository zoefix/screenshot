import Foundation

/// A program such as Codex that the user has installed on this Mac and signed in to. It improves translations with the plan that
/// the user has there. In the code these are assistants, because the agent is the resident app. Claude is left out on purpose:
/// accounts have been suspended for being used by other programs like this.
public enum Assistant: String, CaseIterable, Codable, PreferenceValue {
    case codex, agy, dsh, qwen

    /// The same in every language.
    public var name: String {
        switch self {
        case .codex: "Codex"
        case .agy: "Antigravity"
        case .dsh: "DeepSeek Harness"
        case .qwen: "Qwen Code"
        }
    }

    /// Who gets the texts and the picture.
    public var company: String {
        switch self {
        case .codex: "OpenAI"
        case .agy: "Google"
        case .dsh: "DeepSeek"
        case .qwen: "Alibaba Cloud"
        }
    }

    /// How `ModelConsent` remembers that the user has agreed. No computer has a name like this.
    public var consent: String { Self.prefix + rawValue }

    private static let prefix = "assistant/"

    public init?(consent: String) {
        guard consent.hasPrefix(Self.prefix) else { return nil }
        self.init(rawValue: String(consent.dropFirst(Self.prefix.count)))
    }
}

/// An assistant, and what it is to think with.
public struct AssistantChoice: Codable, Sendable, Equatable {
    public var assistant: Assistant
    /// Empty for the usual one.
    public var model: String
    /// Empty for how hard the model thinks by itself.
    public var effort: String

    public init(_ assistant: Assistant, model: String = "", effort: String = "") {
        self.assistant = assistant
        self.model = model
        self.effort = effort
    }

    /// For `AppPaths.assistants`, which looks at them closely.
    public var arguments: [String] {
        ["translate", assistant.rawValue] + (model.isEmpty ? [] : effort.isEmpty ? [model] : [model, effort])
    }
}

/// Why an assistant cannot translate, in the words of the program that asks it.
public enum AssistantTrouble: String, Codable, Sendable, CaseIterable {
    case missing, old, strange
    /// macOS does not let it be started without what the user has allowed this app, such as recording the screen.
    case rights
    case login, limit, offline, slow, busy, model, gone, other

    public var problem: ModelProblem {
        switch self {
        case .missing: .missing
        case .old: .tooOld
        case .strange, .rights: .strange
        case .login: .signedOut
        case .limit: .noCredit
        case .offline: .unreachable
        case .slow, .gone: .noAnswer
        case .busy: .overloaded
        case .model: .unknownModel
        case .other: .other(status: 0)
        }
    }
}

/// What there is to know about an assistant without asking it anything.
public struct AssistantReport: Decodable, Sendable, Equatable {
    public struct Model: Decodable, Sendable, Hashable, Identifiable {
        public var id: String
        public var name: String
        /// From little to much, empty if there is nothing to choose.
        public var efforts: [String]
        /// How hard it thinks by itself, as far as anybody knows.
        public var effort: String?
        /// Who offers it, if there is more than one way to it. The server that gets the texts if it is paid.
        public var by: String?
        /// Every word of it costs money. It is not used before the user has chosen it.
        public var paid: Bool?

        public init(id: String, name: String, efforts: [String] = [], effort: String? = nil, by: String? = nil, paid: Bool? = nil) {
            self.id = id
            self.name = name
            self.efforts = efforts
            self.effort = effort
            self.by = by
            self.paid = paid
        }
    }

    public struct Pick: Decodable, Sendable, Equatable {
        public var model: String
        public var effort: String?

        public init(model: String, effort: String? = nil) {
            self.model = model
            self.effort = effort
        }
    }

    public var assistant: Assistant
    /// Nil when it can be used.
    public var trouble: AssistantTrouble?
    public var models: [Model]
    /// What it thinks with as long as the user has not chosen. Nil if it does nothing before that.
    public var usual: Pick?

    public init(_ assistant: Assistant, trouble: AssistantTrouble? = nil, models: [Model] = [], usual: Pick? = nil) {
        self.assistant = assistant
        self.trouble = trouble
        self.models = models
        self.usual = usual
    }
}

/// Where better words than those of this Mac come from.
public enum ModelSource: Sendable, Equatable {
    case service(ModelService)
    case assistant(Assistant)

    /// Nil for a service that only the user knows.
    public var name: String? {
        switch self {
        case .service(let service): service.name
        case .assistant(let assistant): assistant.name
        }
    }
}
