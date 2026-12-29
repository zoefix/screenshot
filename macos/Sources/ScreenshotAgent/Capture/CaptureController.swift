import AppKit
import ScreenshotKit

/// Runs captures from the shortcut to the finished image, one at a time.
final class CaptureController {
    enum Mode { case area, window, screen, lastArea }

    /// Called when a capture failed because macOS does not allow it.
    var onPermissionMissing: (() -> Void)?
    /// Takes over what becomes neither a copy nor a file.
    var onOther: ((Selection, ContentLoader) -> Void)?

    private let environment: CaptureEnvironment
    private let source: any ScreenSource
    private let preferences: Preferences
    private let delivery: ImageDelivery
    private var session: SelectionSession?
    private var countdown: Countdown?
    private var isBusy = false
    private var lastArea: CGRect?

    init(source: any ScreenSource, preferences: Preferences, delivery: ImageDelivery, environment: CaptureEnvironment = .system) {
        self.environment = environment
        self.source = source
        self.preferences = preferences
        self.delivery = delivery
    }

    var hasLastArea: Bool { lastArea != nil }
    /// For checks: the overlay in use, if any.
    var currentSession: SelectionSession? { session }

    func start(_ mode: Mode, after seconds: Int = 0) {
        // The shortcut works as a switch: pressed again, it puts the screen back.
        if let session { return session.cancel() }
        if let countdown { return countdown.cancel() }
        guard !isBusy else { return }
        guard seconds > 0 else { return begin(mode) }
        countdown = Countdown(seconds: seconds) { [weak self] finished in
            self?.countdown = nil
            if finished { self?.begin(mode) }
        }
    }

    private func begin(_ mode: Mode) {
        isBusy = true
        Task {
            do {
                switch mode {
                case .area, .window: try await select(onlyWindows: mode == .window)
                case .screen: try await captureScreen()
                case .lastArea: try await captureLastArea()
                }
            } catch CaptureError.noPermission {
                isBusy = false
                onPermissionMissing?()
            } catch {
                isBusy = false
                Log.capture.error("Capture failed: \(String(describing: error), privacy: .public)")
                Toast.show(L("error.capture"), symbol: "exclamationmark.triangle", seconds: 4)
            }
        }
    }

    private var options: CaptureOptions {
        CaptureOptions(
            includesPointer: preferences[Key.showCursor], includesOwnWindows: !preferences[Key.excludeOwnWindows],
            includesDesktopIcons: !preferences[Key.hideDesktopIcons])
    }

    private func select(onlyWindows: Bool) async throws {
        let screens = environment.screens()
        let windows = source.windows()
        let isFrozen = preferences[Key.freezeScreen]
        let frames = isFrozen ? try await source.capture(screens.map(\.display), options: options) : []
        // A display may have gone while the pictures were taken.
        guard screens == environment.screens() else { throw CaptureError.failed("displays changed") }
        let freeze = { [source, options] in try await source.capture(screens.map(\.display), options: options) }
        let session = SelectionSession(
            environment: environment, screens: screens, frames: frames, windows: windows, preferences: preferences, onlyWindows: onlyWindows,
            freeze: freeze
        ) { [weak self] selection in
            guard let self else { return }
            self.session = nil
            self.isBusy = false
            if let selection { self.finish(selection) }
        }
        self.session = session
        session.begin()
    }

    private func captureScreen() async throws {
        let pointer = environment.pointer(), displays = environment.screens().map(\.display)
        guard let display = displays.first(where: { $0.frame.contains(pointer) }) ?? displays.first else { throw CaptureError.failed("no display") }
        let frames = try await source.capture([display], options: options)
        isBusy = false
        finish(selection(display.frame, frames, [display]), remembersArea: false)
    }

    private func captureLastArea() async throws {
        let displays = environment.screens().map(\.display)
        guard let area = lastArea, displays.contains(where: { $0.frame.intersects(area) }) else {
            isBusy = false
            return start(.area)
        }
        let touched = displays.filter { $0.frame.intersects(area) }
        let frames = try await source.capture(touched, options: options)
        isBusy = false
        finish(selection(area, frames, touched))
    }

    private func selection(_ rect: CGRect, _ frames: [Frame], _ displays: [Display]) -> Selection {
        let center = CGPoint(x: rect.midX, y: rect.midY), owner = source.windows().first { $0.frame.contains(center) }
        return Selection(
            rect: rect, window: nil, frames: frames, displays: displays, style: preferences[Key.outputStyle], action: .copy,
            appName: owner?.appName, bundleID: owner?.bundleID)
    }

    private func finish(_ selection: Selection, remembersArea: Bool = true) {
        if remembersArea { lastArea = selection.rect }
        let loader = ContentLoader(source: source, options: options)
        switch selection.action {
        case .copy, .save: delivery.deliver(selection, using: loader)
        case .pin, .read, .scroll, .edit: onOther?(selection, loader)
        }
    }
}
