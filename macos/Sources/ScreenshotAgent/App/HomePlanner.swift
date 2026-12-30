import Export
import ScreenshotKit

/// Plans translations like the one it asks, but can keep a picture on this Mac that nobody has chosen in a window of this app. The user may
/// still hand it to the model, from the menu of the translation.
final class HomePlanner: TranslationPlanning {
    private let planner: any TranslationPlanning
    private var staysHome = false

    init(_ planner: any TranslationPlanning) { self.planner = planner }

    /// Whatever begins in here stays on this Mac until the user wants something else.
    func atHome(_ begin: () -> Void) {
        staysHome = true
        begin()
        staysHome = false
    }

    func plan(for content: ImageContent, app: String?) -> TranslationPlan {
        var plan = planner.plan(for: content, app: app)
        if staysHome { (plan.job.model, plan.job.assistant) = (nil, nil) }
        return plan
    }
}
