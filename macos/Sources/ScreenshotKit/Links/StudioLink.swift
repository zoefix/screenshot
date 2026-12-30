import AppKit

/// A window of Studio, written as `settings`, `settings/style`, `onboarding`, `update`, `history`, `editor/<id>` or
/// `movie/<path>`.
public enum StudioWindow: Hashable, Sendable {
    case settings(SettingsPane)
    case onboarding
    case update
    case history
    /// The editor, with the capture of this identifier.
    case editor(String)
    /// The movie at this path, to cut and convert it. The user could open the same file in any app.
    case movie(String)

    public init?(text: String) {
        let parts = text.split(separator: "/", maxSplits: 1).map(String.init)
        switch parts.first {
        case "settings": self = .settings(parts.count > 1 ? SettingsPane(rawValue: parts[1]) ?? .general : .general)
        case "onboarding": self = .onboarding
        case "update": self = .update
        case "history": self = .history
        case "editor":
            // It becomes part of a path, so nothing but an identifier may pass.
            guard parts.count > 1, let id = UUID(uuidString: parts[1]) else { return nil }
            self = .editor(id.uuidString)
        case "movie":
            guard parts.count > 1, parts[1].hasPrefix("/"), parts[1].utf8.count <= Int(PATH_MAX) else { return nil }
            self = .movie(parts[1])
        default: return nil
        }
    }

    public var text: String {
        switch self {
        case .settings(let pane): "settings/" + pane.rawValue
        case .onboarding: "onboarding"
        case .update: "update"
        case .history: "history"
        case .editor(let id): "editor/" + id
        case .movie(let path): "movie/" + path
        }
    }
}

public enum SettingsPane: String, CaseIterable, Sendable {
    case general, shortcuts, capture, recording, style, translation, history, privacy, about
}

public enum StudioLink {
    private static let name = Notification.Name(AppIdentity.bundleID + ".studio")
    private static let argument = "--window"

    /// Opens the window in Studio, starting Studio when it is not running.
    @MainActor
    public static func show(_ window: StudioWindow) {
        if let running = NSRunningApplication.runningApplications(withBundleIdentifier: AppIdentity.studioBundleID).first(where: { !$0.isTerminated }) {
            DistributedNotificationCenter.default().postNotificationName(name, object: window.text, userInfo: nil, deliverImmediately: true)
            running.activate()
            return
        }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.arguments = arguments(for: window)
        configuration.addsToRecentItems = false
        NSWorkspace.shared.openApplication(at: AppPaths.studioApp, configuration: configuration) { @Sendable _, error in
            if let error { Log.studio.error("Studio did not open: \(error.localizedDescription, privacy: .public)") }
        }
    }

    /// What to start Studio with so it opens this window.
    public static func arguments(for window: StudioWindow) -> [String] { [argument, window.text] }

    /// The window Studio was started for.
    public static var launchWindow: StudioWindow {
        let arguments = ProcessInfo.processInfo.arguments
        guard let index = arguments.firstIndex(of: argument), index + 1 < arguments.count else { return .settings(.general) }
        return StudioWindow(text: arguments[index + 1]) ?? .settings(.general)
    }

    public static func observe(_ handler: @escaping @MainActor @Sendable (StudioWindow) -> Void) -> AnyObject {
        DistributedObservation(name) { text in
            if let window = StudioWindow(text: text) { handler(window) }
        }
    }
}
