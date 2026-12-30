import CoreGraphics
import ScreenshotCore

/// The same text in all languages of the check. The simplified form of Chinese is made from the traditional one.
nonisolated struct Phrase: Sendable {
    let english: String
    let japanese: String
    let korean: String
    let chinese: String

    init(_ english: String, _ japanese: String, _ korean: String, _ chinese: String) {
        self.english = english
        self.japanese = japanese
        self.korean = korean
        self.chinese = chinese
    }

    func text(in language: String) -> String {
        switch language {
        case "en": english
        case "ja": japanese
        case "ko": korean
        case "zh-Hans": toSimplified(text: chinese)
        default: chinese
        }
    }
}

/// From which language into which.
nonisolated enum TranslationWay: String, CaseIterable, Sendable {
    case english, japanese, korean, simplified, back, mixed

    var name: String {
        switch self {
        case .english: "en → zh-Hant"
        case .japanese: "ja → zh-Hant"
        case .korean: "ko → zh-Hant"
        case .simplified: "zh-Hans → zh-Hant"
        case .back: "zh-Hant → en"
        case .mixed: "mixed → zh-Hant"
        }
    }

    var target: String { self == .back ? "en" : "zh-Hant" }

    /// The language of a text. In a mixed scene it is another one than that of the text before.
    func source(_ number: Int) -> String {
        switch self {
        case .english: "en"
        case .japanese: "ja"
        case .korean: "ko"
        case .simplified: "zh-Hans"
        case .back: "zh-Hant"
        case .mixed: ["en", "ja", "ko", "zh-Hans"][number % 4]
        }
    }
}

/// A made-up screen of which every text is known.
struct TranslationScene {
    typealias Style = SceneCanvas.Style

    /// What has to become of a text.
    enum Fate {
        case translated
        /// An address, a number, code: no pixel of it may change.
        case kept
        /// It is the same in both languages, so nobody can tell whether it was translated.
        case either
    }

    /// A text that was drawn. Places are in pixels.
    struct Known {
        let text: String
        let fate: Fate
        /// Around the letters of each line.
        let lines: [CGRect]
        /// The middle of the first line as people see it: half way up its capital letters, or that of its characters.
        let middle: CGFloat
        /// The size of the font.
        let size: CGFloat
        let color: UInt32
        let isCentered: Bool
        /// What a translation must not leave: a button, a card, a cell.
        let container: CGRect
    }

    let name: String
    let size: CGSize
    let draw: @MainActor (SceneCanvas) -> Void

    /// For files, and for whoever wants to see only this one.
    var shortName: String { name.replacing(" ", with: "-") }

    static var all: [TranslationScene] { [web, settings, document, chat, editor, menu, table, cards, photo, toolbar] }
}
