import ScreenshotKit
import ServiceManagement

enum LoginItem {
    /// Follows the preference, then writes back what the system made of it.
    static func apply(_ preferences: Preferences) {
        let service = SMAppService.mainApp, wanted = preferences[Key.launchAtLogin]
        do {
            if wanted, service.status != .enabled { try service.register() }
            if !wanted, service.status == .enabled { try service.unregister() }
        } catch {
            Log.app.error("Login item: \(error.localizedDescription, privacy: .public)")
        }
        if wanted, service.status == .requiresApproval { SMAppService.openSystemSettingsLoginItems() }
        publish(preferences)
    }

    static func publish(_ preferences: Preferences) {
        let isEnabled = SMAppService.mainApp.status == .enabled
        if preferences[Key.launchAtLogin] != isEnabled { preferences[Key.launchAtLogin] = isEnabled }
    }
}
