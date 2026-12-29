import Foundation
import ScreenshotKit

/// Lends this app the system's ⇧⌘3 and ⇧⌘4. They go back as soon as the app quits or the user changes their mind.
enum SystemShortcuts {
    static let screen = HotKey(keyCode: 20, modifiers: [.command, .shift])
    static let area = HotKey(keyCode: 21, modifiers: [.command, .shift])

    /// Numbers of "save picture of screen as a file" and "save picture of selected area as a file".
    private static let identifiers = ["28", "30"]
    private static let domain = "com.apple.symbolichotkeys" as CFString
    private static let key = "AppleSymbolicHotKeys" as CFString
    /// Which of them were on before, so nothing the user had switched off comes back on.
    private static let borrowed = PreferenceKey("state.borrowedShortcuts", "")

    static func borrow(_ preferences: Preferences) {
        guard preferences[borrowed].isEmpty else { return }
        var all = current(), taken: [String] = []
        for identifier in identifiers where isEnabled(all[identifier]) {
            all[identifier] = entry(all[identifier], identifier: identifier, enabled: false)
            taken.append(identifier)
        }
        guard !taken.isEmpty else { return }
        preferences[borrowed] = taken.joined(separator: ",")
        apply(all)
    }

    static func giveBack(_ preferences: Preferences) {
        let taken = preferences[borrowed].split(separator: ",").map(String.init).filter(identifiers.contains)
        guard !taken.isEmpty else { return }
        var all = current()
        for identifier in taken { all[identifier] = entry(all[identifier], identifier: identifier, enabled: true) }
        apply(all)
        preferences.reset(borrowed)
    }

    private static func current() -> [String: Any] { CFPreferencesCopyAppValue(key, domain) as? [String: Any] ?? [:] }

    /// The system leaves out entries that were never changed; those are on.
    private static func isEnabled(_ entry: Any?) -> Bool {
        guard let entry = entry as? [String: Any] else { return true }
        return (entry["enabled"] as? NSNumber)?.boolValue ?? true
    }

    private static func entry(_ existing: Any?, identifier: String, enabled: Bool) -> [String: Any] {
        var entry = existing as? [String: Any] ?? [
            "value": ["parameters": identifier == "28" ? [51, 20, 1_179_648] : [52, 21, 1_179_648], "type": "standard"] as [String: Any],
        ]
        entry["enabled"] = enabled
        return entry
    }

    private static func apply(_ all: [String: Any]) {
        CFPreferencesSetAppValue(key, all as CFDictionary, domain)
        CFPreferencesAppSynchronize(domain)
        // Makes the window server read the change without logging out.
        let tool = URL(filePath: "/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings")
        guard FileManager.default.isExecutableFile(atPath: tool.path) else { return }
        let process = Process()
        process.executableURL = tool
        process.arguments = ["-u"]
        try? process.run()
    }
}
