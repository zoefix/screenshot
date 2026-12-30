import AppKit
import ScreenshotKit

/// The screen recording permission of this app.
enum ScreenPermission {
    static let statusArgument = "--permission-status"

    static var isGranted: Bool { CGPreflightScreenCaptureAccess() }

    static func request() { CGRequestScreenCaptureAccess() }

    static func refresh(_ preferences: Preferences) async {
        var isAllowed = isGranted
        if !isAllowed { isAllowed = await FreshLook.answer(to: statusArgument) ?? false }
        if preferences[Key.screenPermission] != isAllowed { preferences[Key.screenPermission] = isAllowed }
    }
}
