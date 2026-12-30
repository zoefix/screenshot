import Foundation
import ScreenshotKit
import Translation

/// Has the system translate, on this Mac. Works only with languages that the user has downloaded.
public struct SystemTranslator: WordTranslating {
    public init() {}

    public func translate(
        _ texts: [NumberedText], from source: String, to target: String, onResult: @escaping @Sendable (NumberedText) async -> Void
    ) async -> TranslationProblem? {
        let (from, to) = (Locale.Language(identifier: source), Locale.Language(identifier: target))
        switch await LanguageAvailability().status(from: from, to: to) {
        case .installed: break
        case .supported: return .missingLanguages(source: source, target: target)
        case .unsupported: return .unsupported(source: source, target: target)
        @unknown default: return .unsupported(source: source, target: target)
        }
        // It can be stopped while it works, which nothing but another thread can do. Its declaration does not say so.
        nonisolated(unsafe) let session = TranslationSession(installedSource: from, target: to)
        let requests = texts.map { TranslationSession.Request(sourceText: $0.text, clientIdentifier: String($0.id)) }
        return await withTaskCancellationHandler { () async -> TranslationProblem? in
            do {
                for try await response in session.translate(batch: requests) {
                    guard let id = response.clientIdentifier.flatMap({ Int($0) }) else { continue }
                    await onResult(NumberedText(id: id, text: response.targetText))
                }
                return nil
            } catch TranslationError.notInstalled {
                return .missingLanguages(source: source, target: target)
            } catch {
                return .failed
            }
        } onCancel: {
            session.cancel()
        }
    }
}
