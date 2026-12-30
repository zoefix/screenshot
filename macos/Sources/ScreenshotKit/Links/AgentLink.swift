import Foundation

/// What Studio may ask the resident app to do. Nothing here is a secret or a privilege: any app of the user could send
/// it, so a command only starts what the user could start from the menu.
public enum AgentCommand: Hashable, Sendable {
    /// Ask the system for the screen recording permission.
    case requestPermission
    /// Look again whether the permission is there, and publish `Key.screenPermission`.
    case refreshPermission
    /// Ask the system for the microphone, and publish `Key.microphonePermission`.
    case requestMicrophone
    /// The same for the camera and `Key.cameraPermission`, and for the keys that are pressed and `Key.keysPermission`.
    case requestCamera
    case requestKeys
    /// Look what the user allows of these three, without asking, and publish it.
    case refreshRecorderPermissions
    /// Ask the system whether long captures may scroll by themselves, and publish `Key.scrollPermission`.
    case requestScrolling
    /// The same without asking.
    case refreshScrolling
    /// Open the area selection, as the shortcut does.
    case capture
    /// While a shortcut is being recorded in the settings, the global ones must not fire.
    case suspendShortcuts
    case resumeShortcuts
    /// Quit and open again, for a new language or a new permission.
    case relaunch
    /// Look at the image with this identifier in `AppPaths.imports` and open it in the editor. Images from elsewhere are
    /// only ever decoded in the encoder service, which Studio cannot reach.
    case openImport(String)
    /// The same, but make it the picture behind images. `Key.backdropPicture` tells when it is there.
    case importBackdrop(String)
    /// Translate the capture with this identifier from the history. Only the resident app gets to the keys of models.
    case translateCapture(String)

    private static let plain: [(String, AgentCommand)] = [
        ("requestPermission", .requestPermission), ("refreshPermission", .refreshPermission), ("capture", .capture),
        ("requestCamera", .requestCamera), ("requestKeys", .requestKeys), ("refreshRecorderPermissions", .refreshRecorderPermissions),
        ("requestMicrophone", .requestMicrophone), ("requestScrolling", .requestScrolling), ("refreshScrolling", .refreshScrolling),
        ("suspendShortcuts", .suspendShortcuts), ("resumeShortcuts", .resumeShortcuts), ("relaunch", .relaunch),
    ]
    private static let openImport = "openImport/", importBackdrop = "importBackdrop/", translateCapture = "translateCapture/"

    public init?(text: String) {
        if let command = Self.plain.first(where: { $0.0 == text })?.1 {
            self = command
        } else if let id = Self.identifier(in: text, after: Self.openImport) {
            self = .openImport(id)
        } else if let id = Self.identifier(in: text, after: Self.importBackdrop) {
            self = .importBackdrop(id)
        } else if let id = Self.identifier(in: text, after: Self.translateCapture) {
            self = .translateCapture(id)
        } else {
            return nil
        }
    }

    /// It becomes part of a path, so nothing but an identifier may pass.
    private static func identifier(in text: String, after start: String) -> String? {
        guard text.hasPrefix(start) else { return nil }
        return UUID(uuidString: String(text.dropFirst(start.count)))?.uuidString
    }

    public var text: String {
        switch self {
        case .openImport(let id): Self.openImport + id
        case .importBackdrop(let id): Self.importBackdrop + id
        case .translateCapture(let id): Self.translateCapture + id
        default: Self.plain.first { $0.1 == self }?.0 ?? ""
        }
    }
}

public enum AgentLink {
    private static let name = Notification.Name(AppIdentity.bundleID + ".command")

    public static func send(_ command: AgentCommand) {
        DistributedNotificationCenter.default().postNotificationName(name, object: command.text, userInfo: nil, deliverImmediately: true)
    }

    public static func observe(_ handler: @escaping @MainActor @Sendable (AgentCommand) -> Void) -> AnyObject {
        DistributedObservation(name) { text in
            if let command = AgentCommand(text: text) { handler(command) }
        }
    }
}
