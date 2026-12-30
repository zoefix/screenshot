import CoreGraphics
import Export
import Foundation
import ScreenshotKit

/// Reads out of the preferences how something is going to be translated. The key is looked up for each job, and gone with it.
struct TranslationPlanner: TranslationPlanning {
    /// What they show is nobody's business, whether the user has thought of it or not.
    private static let passwordManagers = ExcludedApps("""
        com.apple.Passwords
        com.apple.keychainaccess
        com.1password.1password
        com.agilebits.onepassword7
        com.bitwarden.desktop
        com.lastpass.LastPass
        com.dashlane.Dashlane
        org.keepassxc.keepassxc
        com.markmcguill.strongbox.mac
        in.sinew.Enpass-Desktop
        """)

    let preferences: Preferences
    var keys: any KeyKeeping = ModelKeys()

    func plan(for content: ImageContent, app: String?) -> TranslationPlan {
        let region = content.region, way = way(app)
        var job = TranslateJob(
            region: CGRect(x: region.x, y: region.y, width: region.width, height: region.height), scale: content.scale,
            target: TranslationLanguages.target(preferences), second: TranslationLanguages.second(preferences), glossary: preferences[Key.glossary])
        switch way {
        case .here(let model): return TranslationPlan(job: job, model: model)
        case .service(let access):
            job.model = access
            return TranslationPlan(job: job, model: .used(.service(access.service)))
        case .assistant(let choice):
            job.assistant = choice
            return TranslationPlan(job: job, model: .used(.assistant(choice.assistant)))
        }
    }

    /// The assistant that would translate a picture of any harmless app, if one would.
    var assistant: AssistantChoice? { if case .assistant(let choice) = way(nil) { choice } else { nil } }

    private enum Way {
        /// Only this Mac, for this reason.
        case here(TranslationPlan.Model)
        case service(ModelAccess)
        case assistant(AssistantChoice)
    }

    private func way(_ app: String?) -> Way {
        switch preferences[Key.translateEngine] {
        case .system: .here(.unwanted)
        case .cloud: way(app, preferences[Key.cloudService])
        case .local: way(app, preferences[Key.localService])
        case .assistant: way(app, preferences[Key.assistant])
        }
    }

    private func way(_ app: String?, _ service: ModelService) -> Way {
        let incomplete = Way.here(.incomplete(.service(service)))
        var access = ModelAccess(
            service: service, endpoint: preferences[Key.modelEndpoint(of: service)], model: preferences[Key.modelName(of: service)])
        guard let host = access.host, !access.model.isEmpty else { return incomplete }
        if !access.isOnThisMac {
            if isPrivate(app) { return .here(.excluded) }
            guard ModelConsent(preferences).includes(host) else { return incomplete }
        }
        access.key = keys.key(for: access) ?? ""
        guard !access.key.isEmpty || !service.needsKey else { return incomplete }
        return .service(access)
    }

    /// It runs on this Mac, but thinks at its company.
    private func way(_ app: String?, _ assistant: Assistant) -> Way {
        if isPrivate(app) { return .here(.excluded) }
        guard ModelConsent(preferences).includes(assistant.consent) else { return .here(.incomplete(.assistant(assistant))) }
        return .assistant(AssistantChoice(
            assistant, model: preferences[Key.assistantModel(of: assistant)], effort: preferences[Key.assistantEffort(of: assistant)]))
    }

    /// Unknown apps count as harmless: pictures from the clipboard or from a file come from nowhere.
    private func isPrivate(_ app: String?) -> Bool {
        Self.passwordManagers.contains(app) || ExcludedApps(preferences[Key.modelExcludedApps]).contains(app)
    }
}
