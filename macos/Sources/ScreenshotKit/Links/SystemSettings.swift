import AppKit

/// The privacy panes of System Settings, under the names the running system uses.
public enum SystemSettings {
    @MainActor
    public static func openScreenRecording() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture") else { return }
        NSWorkspace.shared.open(url)
    }

    @MainActor
    public static func openMicrophone() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone") else { return }
        NSWorkspace.shared.open(url)
    }

    @MainActor
    public static func openCamera() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera") else { return }
        NSWorkspace.shared.open(url)
    }

    /// Where the user allows an app to see which keys are pressed.
    @MainActor
    public static func openInputMonitoring() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent") else { return }
        NSWorkspace.shared.open(url)
    }

    /// Where the user allows an app to control the Mac. Turning the wheel takes that, and nothing less will do.
    @MainActor
    public static func openControl() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") else { return }
        NSWorkspace.shared.open(url)
    }

    @MainActor
    public static func openKeyboardShortcuts() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.Keyboard-Settings.extension?Shortcuts") else { return }
        NSWorkspace.shared.open(url)
    }

    /// The languages of the system, with those for translations.
    @MainActor
    public static func openLanguages() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.Localization-Settings.extension") else { return }
        NSWorkspace.shared.open(url)
    }

    /// What the running system calls the pane that `openControl` leads to.
    public static var controlName: String { L("permission.control.\(control(in: ProcessInfo.processInfo.operatingSystemVersion))") }

    /// From macOS 27.3 the user may allow it for single apps only. Then the system still says no to an app that asks whether it is allowed.
    public static var controlsSingleApps: Bool { control(in: ProcessInfo.processInfo.operatingSystemVersion) == "override" }

    static func control(in version: OperatingSystemVersion) -> String {
        switch (version.majorVersion, version.minorVersion) {
        case (...26, _): "accessibility"
        case (27, ..<3): "devices"
        default: "override"
        }
    }

    /// From macOS 27.3 an app may be missing from the list, and the user has to add it.
    public static var screenRecordingNeedsManualAdd: Bool {
        ProcessInfo.processInfo.isOperatingSystemAtLeast(OperatingSystemVersion(majorVersion: 27, minorVersion: 3, patchVersion: 0))
    }
}
