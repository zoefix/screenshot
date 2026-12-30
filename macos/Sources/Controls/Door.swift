import AppKit

/// The way into the app: one of the addresses that it knows, see `OutsideCommand` in ScreenshotKit. This program is a stranger to it,
/// with neither its preferences nor its permissions, and the system starts it only for as long as an action takes.
enum Door {
    private static let scheme = "screenshot://"

    static func open(_ address: String) async throws {
        guard let address = URL(string: scheme + address) else { throw CocoaError(.formatting) }
        // From `Contents/PlugIns/Controls.appex`. No other app that knows this kind of address gets it.
        let app = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let configuration = NSWorkspace.OpenConfiguration()
        // Whatever is going to be captured stays in front.
        configuration.activates = false
        configuration.addsToRecentItems = false
        _ = try await NSWorkspace.shared.open([address], withApplicationAt: app, configuration: configuration)
    }
}
