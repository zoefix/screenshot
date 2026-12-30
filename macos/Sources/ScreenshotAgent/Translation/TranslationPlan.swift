import Export
import ScreenshotKit

/// How a picture is going to be translated.
struct TranslationPlan {
    /// Whether a model takes part.
    enum Model: Equatable {
        /// The user keeps everything on this Mac.
        case unwanted
        case used(ModelService)
        /// The key, the name of the model or the consent of the user is missing.
        case incomplete(ModelService)
        /// The picture shows an app that is none of a model's business.
        case excluded
    }

    var job: TranslateJob
    var model: Model
}

/// Knows how the user wants to have things translated.
protocol TranslationPlanning {
    /// `app` is the bundle identifier of the app that the picture shows.
    func plan(for content: ImageContent, app: String?) -> TranslationPlan
}
