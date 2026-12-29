import CoreGraphics
import ScreenshotKit

/// What the user decided on.
nonisolated struct Selection: Sendable {
    enum Action: Sendable { case copy, save }

    /// Desktop points.
    var rect: CGRect
    /// Set when a whole window was chosen, so it can be captured with its own corners.
    var window: WindowInfo?
    /// The frozen pictures the area lies on; empty when the screen was not frozen.
    var frames: [Frame]
    var displays: [Display]
    var style: OutputStyle
    var action: Action
    var appName: String?
}
