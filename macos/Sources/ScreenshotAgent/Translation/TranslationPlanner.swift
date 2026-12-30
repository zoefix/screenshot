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
        let region = content.region, (access, model) = access(app)
        let job = TranslateJob(
            region: CGRect(x: region.x, y: region.y, width: region.width, height: region.height), scale: content.scale,
            target: TranslationLanguages.target(preferences), second: TranslationLanguages.second(preferences), model: access,
            glossary: preferences[Key.glossary])
        return TranslationPlan(job: job, model: model)
    }

    private func access(_ app: String?) -> (ModelAccess?, TranslationPlan.Model) {
        let service: ModelService
        switch preferences[Key.translateEngine] {
        case .system: return (nil, .unwanted)
        case .cloud: service = preferences[Key.cloudService]
        case .local: service = preferences[Key.localService]
        }
        var access = ModelAccess(
            service: service, endpoint: preferences[Key.modelEndpoint(of: service)], model: preferences[Key.modelName(of: service)])
        guard let host = access.host, !access.model.isEmpty else { return (nil, .incomplete(service)) }
        if !access.isOnThisMac {
            // Unknown apps count as harmless: pictures from the clipboard or from a file come from nowhere.
            if Self.passwordManagers.contains(app) || ExcludedApps(preferences[Key.modelExcludedApps]).contains(app) { return (nil, .excluded) }
            guard ModelConsent(preferences).includes(host) else { return (nil, .incomplete(service)) }
        }
        access.key = keys.key(for: access) ?? ""
        guard !access.key.isEmpty || !service.needsKey else { return (nil, .incomplete(service)) }
        return (access, .used(service))
    }
}
