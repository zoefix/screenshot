import ScreenshotKit

/// What comes from whoever translates, one after the other, and how it ends.
nonisolated enum TranslationStep: Sendable {
    case event(TranslationEvent)
    case ended(TranslationOutcome)
    /// Without an outcome, because the service is gone.
    case failed
}

nonisolated extension Translating {
    /// The work ends as soon as nobody listens any more.
    func steps(_ picture: Bitmap, _ job: TranslateJob) -> AsyncStream<TranslationStep> {
        AsyncStream { continuation in
            let work = Task {
                do {
                    let outcome = try await self.translate(picture, job: job) { event in _ = continuation.yield(.event(event)) }
                    continuation.yield(.ended(outcome))
                } catch {
                    if !(error is CancellationError) {
                        // Only what kind of error it is: its text could have something of the answer in it.
                        Log.app.error("Translation stopped: \(String(describing: type(of: error)), privacy: .public)")
                        continuation.yield(.failed)
                    }
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in work.cancel() }
        }
    }
}
