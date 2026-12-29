import Foundation

/// What Studio may ask the resident app to do. Nothing here is a secret or a privilege: any app of the user could send
/// it, so a command only starts what the user could start from the menu.
public enum AgentCommand: String, Sendable {
    /// Ask the system for the screen recording permission.
    case requestPermission
    /// Look again whether the permission is there, and publish `Key.screenPermission`.
    case refreshPermission
    /// Open the area selection, as the shortcut does.
    case capture
    /// While a shortcut is being recorded in the settings, the global ones must not fire.
    case suspendShortcuts
    case resumeShortcuts
    /// Quit and open again, for a new language or a new permission.
    case relaunch
}

public enum AgentLink {
    private static let name = Notification.Name(AppIdentity.bundleID + ".command")

    public static func send(_ command: AgentCommand) {
        DistributedNotificationCenter.default().postNotificationName(name, object: command.rawValue, userInfo: nil, deliverImmediately: true)
    }

    public static func observe(_ handler: @escaping @MainActor @Sendable (AgentCommand) -> Void) -> AnyObject {
        DistributedObservation(name) { text in
            if let command = AgentCommand(rawValue: text) { handler(command) }
        }
    }
}
