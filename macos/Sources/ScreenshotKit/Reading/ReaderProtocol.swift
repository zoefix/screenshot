import Foundation
import IOSurface

/// The service that finds text and codes in an image, and translates it. Vision keeps well over 100 MB for as long as its
/// process lives, so the service ends after a few idle seconds.
@objc public protocol ReaderProtocol {
    /// `job` is a `ReadJob` as JSON. The reply carries a `ReadResult` as JSON or the reason there is none.
    func read(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void)

    /// Lets the system prepare its models, which takes up to a minute the first time after an installation. One step
    /// after the other, so that a picture never waits for all of them. The reply says whether this was the last one.
    func prepare(step: Int, reply: @escaping @Sendable (Bool) -> Void)

    /// `job` is a `TranslateJob` as JSON. What is ready goes to the `TranslateObserver` of the connection. The reply comes
    /// after all of that, with a `TranslationOutcome` as JSON or the reason there is none. If the job has an assistant, `questions`
    /// and `answers` lead to it, because the service may not start any programs.
    func translate(
        _ surface: IOSurface, job: Data, questions: FileHandle?, answers: FileHandle?, reply: @escaping @Sendable (Data?, String?) -> Void)

    /// `job` is a `LetterJob` as JSON. The reply carries an atlas and `[LetteredBlock]` as JSON, or the reason there is none.
    func letter(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (IOSurface?, Data?, String?) -> Void)

    /// Tries to reach a service. `access` is a `ModelAccess` as JSON and the reply a `ModelCheck`, nil if that was none.
    func check(_ access: Data, reply: @escaping @Sendable (Data?) -> Void)
}

/// What the service tells while it translates.
@objc public protocol TranslateObserver {
    /// A `TranslationPage` as JSON.
    func found(page: Data)
    /// `blocks` is `[LetteredBlock]` as JSON. Their pictures are in the atlas: BGRA, premultiplied, in sRGB unless the
    /// surface says otherwise.
    func lettered(_ atlas: IOSurface, blocks: Data)
    /// A model has got its request.
    func refining()
}

public struct ReadJob: Codable, Sendable, Equatable {
    /// The part of the surface to look at, in pixels.
    public var region: CGRect
    /// Pixels per point.
    public var scale: Double
    public var findsText: Bool
    public var findsCodes: Bool
    /// Also reports where every word is, so that text can be selected in the picture.
    public var findsWords: Bool
    /// Also reports where e-mail addresses, phone numbers, card numbers and keys are.
    public var findsSecrets: Bool
    /// BCP 47, the preferred ones first. Empty lets the system decide.
    public var languages: [String]

    public init(
        region: CGRect, scale: Double, findsText: Bool = true, findsCodes: Bool = true, findsWords: Bool = false,
        findsSecrets: Bool = false, languages: [String] = []
    ) {
        self.region = region
        self.scale = scale
        self.findsText = findsText
        self.findsCodes = findsCodes
        self.findsWords = findsWords
        self.findsSecrets = findsSecrets
        self.languages = languages
    }
}

/// Places are in pixels of the region that was read, from its top left corner.
public struct ReadResult: Codable, Sendable, Equatable {
    /// In the order people read them.
    public var blocks: [TextBlock]
    /// All blocks as one text, with tabs between the cells of tables.
    public var text: String
    /// The lines the way they are on the screen, with every break and every indentation.
    public var layout: String
    public var codes: [FoundCode]
    public var secrets: [FoundSecret]

    public init(
        blocks: [TextBlock] = [], text: String = "", layout: String = "", codes: [FoundCode] = [], secrets: [FoundSecret] = []
    ) {
        self.blocks = blocks
        self.text = text
        self.layout = layout
        self.codes = codes
        self.secrets = secrets
    }
}

/// Lines that belong together, such as a paragraph, a heading or a cell of a table.
public struct TextBlock: Codable, Sendable, Equatable {
    public enum Kind: String, Codable, Sendable, CaseIterable {
        case paragraph, heading, item, cell
        /// A short text on its own, as on a button, on a tab or in a menu.
        case button
    }

    public var kind: Kind
    public var lines: [TextLine]
    /// The lines joined the way a person would type them: without breaks that only the width of the page has caused.
    public var text: String
    public var area: CGRect

    public init(kind: Kind = .paragraph, lines: [TextLine], text: String, area: CGRect) {
        self.kind = kind
        self.lines = lines
        self.text = text
        self.area = area
    }
}

public struct TextLine: Codable, Sendable, Equatable {
    public var text: String
    public var area: CGRect
    /// 0 to 1.
    public var confidence: Double
    /// From the first to the last. Empty unless the job asks for them.
    public var words: [TextWord]

    public init(text: String, area: CGRect, confidence: Double, words: [TextWord] = []) {
        self.text = text
        self.area = area
        self.confidence = confidence
        self.words = words
    }
}

/// A word, or a single character of Chinese, Japanese and Korean.
public struct TextWord: Codable, Sendable, Equatable {
    /// In UTF-16 units of the line.
    public var range: Range<Int>
    public var area: CGRect

    public init(range: Range<Int>, area: CGRect) {
        self.range = range
        self.area = area
    }
}

/// A QR code or a bar code.
public struct FoundCode: Codable, Sendable, Equatable {
    public var text: String
    public var isQR: Bool
    public var area: CGRect

    public init(text: String, isQR: Bool, area: CGRect) {
        self.text = text
        self.isQR = isQR
        self.area = area
    }
}

/// Something that should not leave this Mac by accident. The text itself is not part of it on purpose.
public struct FoundSecret: Codable, Sendable, Equatable {
    public enum Kind: String, Codable, Sendable, CaseIterable { case email, phone, card, key }

    public var kind: Kind
    /// One for each line it covers.
    public var areas: [CGRect]

    public init(kind: Kind, areas: [CGRect]) {
        self.kind = kind
        self.areas = areas
    }
}
