import ScreenshotKit

/// Who translates, how far that is, and what the user has to know.
enum TranslationStatus: Equatable {
    case reading
    /// Reading for the first time after an installation takes about half a minute.
    case preparing
    case translating
    case refining(ModelSource)
    /// The model has too much to do and goes on by itself after a while.
    case waiting(ModelSource, seconds: Int)
    /// Nil stands for this Mac.
    case done(ModelSource?)
    case notice(TranslationNotice)

    var isBusy: Bool {
        switch self {
        case .reading, .preparing, .translating, .refining, .waiting: true
        case .done, .notice: false
        }
    }

    var text: String {
        switch self {
        case .reading: L("read.reading")
        case .preparing: L("read.waiting")
        case .translating: L("translate.busy")
        case .refining(let source): source.joined(L("translate.refining", source.title))
        case .waiting(let source, let seconds): source.joined(L("translate.waiting", source.title, seconds))
        case .done(let source): source.map { $0.joined(L("translate.refined", $0.title)) } ?? L("translate.here")
        case .notice(let notice): notice.text
        }
    }

    /// The whole story, when the text is only the beginning of it.
    var detail: String? {
        switch self {
        case .waiting: L("translate.waiting.note")
        case .notice(let notice): notice.detail
        default: nil
        }
    }

    var symbol: String? {
        switch self {
        case .done(let source): source == nil ? "laptopcomputer" : "checkmark.circle.fill"
        case .notice(let notice): notice.symbol
        default: nil
        }
    }

    var actions: [TranslationAction] {
        if case .notice(let notice) = self { notice.actions } else { [] }
    }

    /// How a translation has ended. What this Mac has done stays in any case.
    static func ended(_ outcome: TranslationOutcome, _ model: TranslationPlan.Model) -> TranslationStatus {
        switch outcome.problem {
        case .noText: return .notice(.noText)
        case .nothingToDo: return .notice(.nothingToDo)
        default: break
        }
        if case .used(let source) = model {
            if outcome.isRefined { return .done(source) }
            if outcome.secrets > 0 { return .notice(.secrets(outcome.secrets)) }
            if let problem = outcome.modelProblem { return .notice(.model(problem, source)) }
        }
        switch outcome.problem {
        case .missingLanguages(let source, let target): return .notice(.missingLanguages(source: source, target: target))
        case .unsupported(let source, let target): return .notice(.unsupported(source: source, target: target))
        case .failed: return .notice(.failed)
        case .noText, .nothingToDo, nil: break
        }
        switch model {
        case .incomplete(let source): return .notice(.incomplete(source))
        case .excluded: return .notice(.excluded)
        case .used, .unwanted: return .done(nil)
        }
    }
}

/// What the user can do about a notice.
enum TranslationAction {
    /// In the settings, where the languages are.
    case download
    /// The model gets everything but the card numbers and keys.
    case cover
    /// The model gets nothing.
    case stay
    case settings
    case retry

    var name: String {
        switch self {
        case .download: L("translation.packs.download")
        case .cover: L("translate.action.cover")
        case .stay: L("translate.action.stay")
        case .settings: L("menu.settings")
        case .retry: L("action.retry")
        }
    }
}

nonisolated extension ModelSource {
    /// Who does the work: the name of the service or the assistant, or only that it is a model.
    var title: String { name ?? L("translate.model") }
    /// Who is to be reached, paid and asked: the same name, or only that it is a service.
    var company: String { name ?? L("translate.service") }

    /// A text with one of these in it.
    func joined(_ text: String) -> String {
        name == nil ? Self.joined(Self.joined(text, around: title), around: company) : text
    }

    /// Unlike a name in Latin letters, a word stands between other Chinese characters without spaces.
    static func joined(_ text: String, around word: String) -> String {
        guard word.unicodeScalars.first?.properties.isIdeographic == true else { return text }
        return text.replacing(word + " ", with: word).replacing(" " + word, with: word)
    }
}
