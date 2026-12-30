import Foundation

/// What happens during a translation, in this order.
public enum TranslationEvent: Sendable {
    /// Once. Everything that can be found out without a translation.
    case page(TranslationPage)
    /// Some blocks are ready. The atlas has their pictures, transparent wherever the original shows through. A block may
    /// come again when a model has found better words.
    case lettered(Bitmap, [LetteredBlock])
    /// The model has got its request.
    case refining
}

/// Translates pictures. The app asks the reader service, and checks bring results of their own.
public protocol Translating: Sendable {
    /// Returns when nothing more is going to come. Everything stops as soon as the task is cancelled, also what a model
    /// is doing.
    func translate(
        _ picture: Bitmap, job: TranslateJob, onEvent: @escaping @Sendable (TranslationEvent) -> Void
    ) async throws -> TranslationOutcome

    /// Writes texts of the user in place of the original.
    func letter(_ picture: Bitmap, job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock])
}
