import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// What the user decided on.
nonisolated struct Selection: Sendable {
    enum Action: Sendable {
        case copy, save, pin
        /// Text and codes instead of an image.
        case read
        /// The same on the screen, but in the user's language.
        case translate
        /// One long image of everything that scrolls through the area.
        case scroll
        /// Continue in the editor.
        case edit
        /// A movie of the area instead of an image.
        case record
    }

    /// Desktop points.
    var rect: CGRect
    /// Further areas, each of which becomes an image of its own.
    var others: [CGRect] = []
    /// Set when a whole window was chosen, so it can be captured with its own corners.
    var window: WindowInfo?
    /// The frozen pictures the area lies on; empty when the screen was not frozen.
    var frames: [Frame]
    var displays: [Display]
    var style: OutputStyle
    var action: Action
    var appName: String?
    /// Of the app whose window is in the middle of the area.
    var bundleID: String?
    /// The bundle identifiers of all apps that can be seen in the area, that one first. A picture of the window alone only shows that one.
    var apps: [String] = []
    /// What was drawn on it, in desktop points; nil when that is nothing.
    var marks: MarkDocument?

    /// The same decision for another area only.
    func alone(_ area: CGRect) -> Selection {
        var selection = self
        selection.rect = area
        selection.others = []
        selection.window = nil
        return selection
    }
}
