import CoreGraphics
import ScreenshotKit

/// The permission to turn the wheel in other apps. Only long captures that scroll by themselves need it, and only after the user has switched
/// that on. macOS has none that is smaller than to control the Mac, and this app does nothing else with it.
enum ScrollPermission {
    static let statusArgument = "--scroll-permission-status"

    /// What macOS said when this process first asked.
    static var isGranted: Bool { CGPreflightPostEventAccess() }

    /// Whether macOS allows it for all apps, going by the last look.
    static func isAllowed(_ preferences: Preferences) -> Bool { preferences[Key.scrollPermission] == .granted }

    /// Whether it is worth a try. Where the user can allow single apps, nothing else tells whether this is one of them.
    static func isUsable(_ preferences: Preferences) -> Bool { isAllowed(preferences) || SystemSettings.controlsSingleApps }

    /// The first time the system itself offers to go to its settings.
    static func request(_ preferences: Preferences) async {
        let hasAsked = preferences[Key.scrollPermission] != .unknown
        CGRequestPostEventAccess()
        await look(preferences, hasAsked: true)
        if hasAsked, !isAllowed(preferences) { SystemSettings.openControl() }
    }

    /// Publishes what the user has allowed or taken back in System Settings meanwhile.
    static func refresh(_ preferences: Preferences) async {
        // The system does not tell a no from a question that was never asked. The switch goes on together with the question.
        await look(preferences, hasAsked: preferences[Key.scrollsItself] || preferences[Key.scrollPermission] != .unknown)
    }

    private static func look(_ preferences: Preferences, hasAsked: Bool) async {
        let isAllowed = await FreshLook.answer(to: statusArgument) ?? isGranted
        preferences[Key.scrollPermission] = isAllowed ? .granted : hasAsked ? .denied : .unknown
    }
}
