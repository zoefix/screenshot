import CoreGraphics
import Foundation

/// What the reader needs to know to translate a picture. Travels as JSON.
public struct TranslateJob: Codable, Sendable, Equatable {
    /// What to do when a model elsewhere would get to see card numbers or keys.
    public enum SecretPolicy: String, Codable, Sendable {
        /// The model gets nothing at all, and the outcome says so.
        case ask
        /// They are covered in the picture and left out of the text.
        case cover
    }

    /// The part of the surface to translate, in pixels.
    public var region: CGRect
    /// Pixels per point.
    public var scale: Double
    /// BCP 47: what the user wants to read.
    public var target: String
    /// BCP 47: for a picture whose text is in the wanted language already. The same as `target` translates only what is
    /// in other languages.
    public var second: String
    /// BCP 47: when the user knows better. Nil recognizes the language.
    public var source: String?
    /// Improves what this Mac has translated. Nil keeps everything on this Mac, unless there is an assistant.
    public var model: ModelAccess?
    /// Does the same in place of a model. The app starts it, and the reader talks to it.
    public var assistant: AssistantChoice?
    public var secrets: SecretPolicy
    /// What this Mac can do was done before. Only the model is asked.
    public var onlyModel: Bool
    /// The identifiers of the blocks whose complete words are in the picture already. A job that only asks the model leaves those alone
    /// unless the model has better ones.
    public var lettered: [Int]
    /// The identifiers of the blocks that a model has translated before, or the user. No model is asked about them again.
    public var finished: [Int] = []
    public var glossary: Glossary
    /// From an earlier job for the same picture, so that nobody has to read it again.
    public var page: TranslationPage?

    public init(
        region: CGRect, scale: Double, target: String, second: String, source: String? = nil, model: ModelAccess? = nil,
        assistant: AssistantChoice? = nil, secrets: SecretPolicy = .ask, onlyModel: Bool = false, lettered: [Int] = [],
        glossary: Glossary = Glossary(), page: TranslationPage? = nil
    ) {
        self.region = region
        self.scale = scale
        self.target = target
        self.second = second
        self.source = source
        self.model = model
        self.assistant = assistant
        self.secrets = secrets
        self.onlyModel = onlyModel
        self.lettered = lettered
        self.glossary = glossary
        self.page = page
    }

    /// Whether anybody is to improve what this Mac translates.
    public var isRefined: Bool { model != nil || assistant != nil }
}

/// Texts of the user to write in place of the original. Travels as JSON.
public struct LetterJob: Codable, Sendable, Equatable {
    public var region: CGRect
    public var scale: Double
    /// With all of its blocks, because they limit the room of each other.
    public var page: TranslationPage
    /// By the identifier of the block.
    public var texts: [Int: String]

    public init(region: CGRect, scale: Double, page: TranslationPage, texts: [Int: String]) {
        self.region = region
        self.scale = scale
        self.page = page
        self.texts = texts
    }
}

/// How a translation has ended. There may be a problem although much was translated.
public struct TranslationOutcome: Codable, Sendable, Equatable {
    /// The model has translated everything it was asked for.
    public var isRefined: Bool
    /// Why this Mac has not translated everything.
    public var problem: TranslationProblem?
    /// Why the model has not.
    public var modelProblem: ModelProblem?
    /// There are so many card numbers and keys that nothing was sent to the model. 0 when that was no reason.
    public var secrets: Int
    /// What the model has refused, so that nobody has to try it again.
    public var refused: [ModelWish]

    public init(
        isRefined: Bool = false, problem: TranslationProblem? = nil, modelProblem: ModelProblem? = nil, secrets: Int = 0, refused: [ModelWish] = []
    ) {
        self.isRefined = isRefined
        self.problem = problem
        self.modelProblem = modelProblem
        self.secrets = secrets
        self.refused = refused
    }
}

public enum TranslationProblem: Codable, Sendable, Equatable {
    /// There is no text in the picture.
    case noText
    /// There is text, but nothing in it that could be translated.
    case nothingToDo
    /// The languages have to be downloaded first.
    case missingLanguages(source: String, target: String)
    /// The system does not translate between these.
    case unsupported(source: String, target: String)
    case failed
}
