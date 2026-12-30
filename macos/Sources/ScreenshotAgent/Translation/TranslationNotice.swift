import ScreenshotKit

/// Something that stands in the way of a translation, or of a better one.
enum TranslationNotice: Equatable {
    case noText, nothingToDo, failed
    case missingLanguages(source: String, target: String)
    case unsupported(source: String, target: String)
    /// There are so many card numbers and keys that the model has not got anything.
    case secrets(Int)
    case model(ModelProblem, ModelSource)
    /// The key, the name of the model or the consent of the user is missing.
    case incomplete(ModelSource)
    /// The user keeps the app in the picture away from models.
    case excluded
    /// What the user has typed did not get into the picture.
    case unwritten

    /// What has happened, in a few words.
    var text: String {
        switch self {
        case .noText: L("translate.notice.noText")
        case .nothingToDo: L("translate.notice.nothingToDo")
        case .failed: L("translate.notice.failed")
        case .missingLanguages(let source, _): L("translate.notice.missing", TranslationLanguages.name(of: source))
        case .unsupported(let source, let target):
            L("translate.notice.unsupported", TranslationLanguages.name(of: source), TranslationLanguages.name(of: target))
        case .secrets(let count): L("translate.notice.secrets", count)
        case .model(let problem, let source): source.joined(L("translate.problem.\(problem.name(for: source))", source.company))
        case .incomplete(let source): source.joined(L("translate.notice.incomplete", source.company))
        case .excluded: L("translate.notice.excluded")
        case .unwritten: L("translate.notice.unwritten")
        }
    }

    /// What it means, and what to do.
    var detail: String {
        switch self {
        case .noText: L("translate.notice.noText.note")
        case .nothingToDo: L("translate.notice.nothingToDo.note")
        case .failed: L("translate.notice.failed.note")
        case .missingLanguages(let source, let target):
            L("translate.notice.missing.note", TranslationLanguages.name(of: source), TranslationLanguages.name(of: target))
        case .unsupported: L("translate.notice.unsupported.note")
        case .secrets: L("translate.notice.secrets.note")
        case .model(let problem, let source): L("translate.problem.\(problem.name(for: source)).note")
        case .incomplete: L("translate.notice.incomplete.note")
        case .excluded: L("translate.notice.excluded.note")
        case .unwritten: L("translate.notice.unwritten.note")
        }
    }

    var symbol: String {
        switch self {
        case .noText: "text.magnifyingglass"
        case .nothingToDo: "checkmark"
        case .missingLanguages: "arrow.down.circle"
        case .secrets: "creditcard.trianglebadge.exclamationmark"
        case .excluded: "hand.raised.fill"
        case .incomplete: "key.fill"
        case .unsupported, .failed, .model, .unwritten: "exclamationmark.triangle.fill"
        }
    }

    /// Whether something went wrong, unlike what is only good to know.
    var isWarning: Bool {
        switch self {
        case .unsupported, .failed, .model, .unwritten, .secrets: true
        case .noText, .nothingToDo, .missingLanguages, .incomplete, .excluded: false
        }
    }

    var actions: [TranslationAction] {
        switch self {
        case .noText, .nothingToDo, .unwritten: []
        case .missingLanguages: [.download]
        case .secrets: [.cover, .stay]
        case .unsupported, .incomplete, .excluded: [.settings]
        case .failed: [.retry]
        case .model(let problem, _): problem.actions
        }
    }
}

private extension ModelProblem {
    /// Part of the keys of its texts.
    func name(for source: ModelSource) -> String {
        let isAssistant = if case .assistant = source { true } else { false }
        return switch self {
        case .badAddress: "address"
        case .noKey: "noKey"
        case .badKey: "badKey"
        // A plan is not refilled with money, but by waiting.
        case .noCredit: isAssistant ? "usedUp" : "noCredit"
        case .tooManyRequests: "tooMany"
        case .unknownModel: "unknownModel"
        case .overloaded: "overloaded"
        case .tooLarge: "tooLarge"
        case .refused: "refused"
        case .noAnswer: "noAnswer"
        case .unreachable: if case .service(let service) = source, ModelService.local.contains(service) { "notRunning" } else { "unreachable" }
        case .missing: "missing"
        case .signedOut: "signedOut"
        case .tooOld: "tooOld"
        case .strange: "strange"
        case .other: "other"
        }
    }

    var actions: [TranslationAction] {
        switch self {
        case .badAddress, .noKey, .badKey, .noCredit, .unknownModel, .missing, .tooOld, .strange: [.settings]
        case .signedOut: [.retry, .settings]
        case .tooManyRequests, .overloaded, .noAnswer, .unreachable, .other: [.retry]
        // Nothing but another picture would help.
        case .tooLarge, .refused: []
        }
    }
}
