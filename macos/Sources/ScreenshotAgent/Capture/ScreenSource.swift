import AppKit
import ScreenshotKit

nonisolated struct CaptureOptions: Sendable {
    var includesPointer = false
    var includesOwnWindows = false
    var includesDesktopIcons = true
    /// Also keeps what is brighter than white, on displays that can show it.
    var keepsLight = false
}

/// One display as it looked when the shortcut was pressed.
nonisolated struct Frame: Sendable {
    var display: Display
    var picture: Bitmap
    /// The same picture with everything that is brighter than white, if somebody wants that and the display can show it.
    var light: CGImage?
}

nonisolated struct WindowInfo: Sendable, Equatable {
    var id: CGWindowID
    var frame: CGRect
    var appName: String?
    var processID: pid_t

    /// Looked up only when it is needed: there may be hundreds of windows.
    @MainActor var bundleID: String? { NSRunningApplication(processIdentifier: processID)?.bundleIdentifier }
}

/// A window on its own: its corners are transparent and nothing covers it.
nonisolated struct WindowShot: Sendable {
    var picture: Bitmap
    var scale: CGFloat
    var light: CGImage?
}

nonisolated enum CaptureError: Error, Equatable {
    case noPermission
    case windowGone
    case failed(String)
}

/// Where pictures of the screen come from. Checks use one that draws its own.
nonisolated protocol ScreenSource: Sendable {
    func capture(_ displays: [Display], options: CaptureOptions) async throws -> [Frame]
    func capture(window: CGWindowID, options: CaptureOptions) async throws -> WindowShot
    /// Ordinary windows on screen, front to back.
    func windows() -> [WindowInfo]
    /// Everything in front of those but the menu bar itself, such as what opens from there. Some can be seen through, and nobody knows
    /// where.
    func overlays() -> [WindowInfo]
}

nonisolated extension ScreenSource {
    func overlays() -> [WindowInfo] { [] }
}
