import AppKit
import Export
import ScreenshotKit

/// Puts translations on the screen, one at a time: a new one takes the place of the one before.
final class TranslationDesk {
    /// What else is known about a picture. Whatever is made out of its translation needs it.
    struct Details {
        var appName: String?
        var kind = CaptureEntry.Kind.selection
        /// Nil for the one from the preferences.
        var style: OutputStyle?

        init(appName: String? = nil, kind: CaptureEntry.Kind = .selection, style: OutputStyle? = nil) {
            self.appName = appName
            self.kind = kind
            self.style = style
        }

        init(_ entry: CaptureEntry) { self.init(appName: entry.appName, kind: entry.kind, style: entry.style) }
    }

    /// Where a translation appears.
    enum Spot {
        /// Exactly on the pixels that it is made from.
        case home
        /// On a picture that is somewhere else on the screen by now, in desktop points.
        case over(CGRect)
        /// In the middle of the display with the pointer.
        case middle
    }

    /// Around a picture in the middle of a display.
    private static let margin: CGFloat = 40

    var outlets = TranslationController.Outlets()
    private(set) var current: TranslationController?
    private let preferences: Preferences
    private let planner: any TranslationPlanning
    private let client: any Translating
    private let pasteboard: NSPasteboard
    private let environment: TranslationEnvironment

    init(
        preferences: Preferences, planner: any TranslationPlanning, client: any Translating, pasteboard: NSPasteboard = .general,
        environment: TranslationEnvironment = .system
    ) {
        self.preferences = preferences
        self.planner = planner
        self.client = client
        self.pasteboard = pasteboard
        self.environment = environment
    }

    /// `apps` are the bundle identifiers of those that the picture shows, the most important one first.
    func open(_ content: ImageContent, apps: [String] = [], details: Details = Details(), at spot: Spot = .home) throws {
        let place = place(of: content, at: spot), region = content.region, picture = content.picture
        let isAlone = region.width == picture.width && region.height == picture.height
        let content = isAlone ? content : try content.cut()
        // Nothing but what the display can show.
        let shown = try content.shrunk(by: place.width / max(content.size.width, 1)).picture
        close()
        var outlets = outlets
        outlets.closed = { [weak self, closed = outlets.closed] in
            self?.current = nil
            closed()
        }
        let controller = TranslationController(
            PictureTranslation(content, apps: apps, preferences: preferences, planner: planner, client: client), picture: shown, at: place,
            apps: apps, details: details, preferences: preferences, pasteboard: pasteboard, environment: environment, outlets: outlets)
        current = controller
        controller.open()
    }

    func close() { current?.close() }

    private func place(of content: ImageContent, at spot: Spot) -> CGRect {
        let size = content.size
        // The display it was on may be gone by now.
        switch spot {
        case .home:
            let wanted = CGRect(origin: content.origin, size: size)
            if environment.screen(wanted.center).frame.intersects(wanted) { return wanted }
        case .over(let place):
            let display = environment.screen(place.center).frame, height = size.height * place.width / max(size.width, 1)
            if abs(height - place.height) <= 1 + 0.02 * place.height {
                // As wide as that, and as high as the picture then is.
                let wanted = CGRect(x: place.minX, y: place.minY, width: place.width, height: height)
                if display.intersects(wanted) { return wanted }
            } else {
                // A long capture has another shape than what was there, and may need more room than there is.
                let wanted = CGRect(origin: place.origin, size: size)
                if display.contains(wanted) { return wanted }
            }
        case .middle: break
        }
        let free = environment.screen(environment.pointer()).free, margin = Self.margin
        let room = CGRect(
            x: free.minX + margin, y: free.minY + margin, width: free.width - 2 * margin, height: free.height - margin - PairLayout.barRoom)
        let factor = max(min(1, room.width / size.width, room.height / size.height), 0.01)
        let shown = CGSize(width: size.width * factor, height: size.height * factor)
        return CGRect(
            x: (room.midX - shown.width / 2).rounded(), y: (room.midY - shown.height / 2).rounded(), width: shown.width, height: shown.height)
    }
}
