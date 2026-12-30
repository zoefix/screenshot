import AppKit

/// Finds apps by the name that people know them by. The history knows no more than that about what is in its pictures, and
/// the user may want to keep some apps away from models.
enum AppDirectory {
    nonisolated static let folders = [
        "/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities", NSHomeDirectory() + "/Applications",
    ]

    /// The bundle identifier. Nil when there is no such app on this Mac.
    static func identifier(named name: String?, in folders: [String] = AppDirectory.folders) async -> String? {
        guard let name, !name.isEmpty else { return nil }
        let running = NSWorkspace.shared.runningApplications.first { $0.localizedName == name }
        if let identifier = running?.bundleIdentifier { return identifier }
        return await installed(name, in: folders)
    }

    @concurrent
    private nonisolated static func installed(_ name: String, in folders: [String]) async -> String? {
        let manager = FileManager.default
        for folder in folders {
            for file in (try? manager.contentsOfDirectory(atPath: folder)) ?? [] where file.hasSuffix(".app") {
                let path = folder + "/" + file, wanted = [name, name + ".app"]
                // Only this one app is opened, because the system keeps in memory what it knows about each of them.
                if wanted.contains(file) || wanted.contains(manager.displayName(atPath: path)) { return Bundle(path: path)?.bundleIdentifier }
            }
        }
        return nil
    }
}
