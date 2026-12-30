import AppKit
import ScreenshotKit

/// Runs captures from the shortcut to the finished image, one at a time.
final class CaptureController {
    enum Mode {
        case area, window, screen, lastArea
        /// The text of an area instead of an image.
        case text
        /// An area in the user's language.
        case translation
        /// Everything that happens in an area.
        case recording

        /// What becomes of an area that is selected already.
        var decision: Selection.Action? {
            switch self {
            case .text: .read
            case .translation: .translate
            case .area, .window, .screen, .lastArea, .recording: nil
            }
        }
    }

    /// Called when a capture failed because macOS does not allow it.
    var onPermissionMissing: (() -> Void)?
    /// Called when somebody begins to select text, so that whatever reads it can get ready.
    var onText: (() -> Void)?
    /// The same for whatever translates it. It gets to know if nothing comes of that.
    var onTranslation: ((_ isCancelled: Bool) -> Void)?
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
    /// Nothing is being selected, counted down or captured.
    var isIdle: Bool { session == nil && countdown == nil && !isBusy }
    /// For checks: the overlay in use, if any.
    var currentSession: SelectionSession? { session }

    func start(_ mode: Mode, after seconds: Int = 0) {
        if mode.decision != nil { onText?() }
        // The shortcut works as a switch: pressed again, it puts the screen back. Those for text take what is selected.
        if let session {
            if let decision = mode.decision, session.stage == .selected { return session.complete(decision) }
            return session.cancel()
        }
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
                case .area: try await select(for: .image)
                case .window: try await select(for: .window)
                case .text: try await select(for: .text)
                case .translation: try await select(for: .translation)
                case .recording: try await select(for: .recording)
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
            includesPointer: preferences[Key.showCursor],
            // The page to practise on during the first steps is a window of this app.
            includesOwnWindows: !preferences[Key.excludeOwnWindows] || !preferences[Key.onboardingDone],
            includesDesktopIcons: !preferences[Key.hideDesktopIcons],
            keepsLight: Machine.capturesLight && preferences[Key.brightCaptures] && preferences[Key.imageFormat].holdsLight)
    }

    private func select(for purpose: SelectionSession.Purpose) async throws {
        if purpose == .translation { onTranslation?(false) }
        // What opens from the menu bar closes as soon as the selection opens, but stays in the picture.
        let screens = environment.screens(), windows = source.windows(), overlays = source.overlays(), pointer = environment.pointer()
        // The display under the pointer comes first: alone, its picture takes a third of the time of three together.
        guard let first = (screens.first { $0.display.frame.contains(pointer) } ?? screens.first)?.display else { throw CaptureError.failed("no display") }
        // What is recorded goes on moving, so the screen does not freeze for that.
        let frames = preferences[Key.freezeScreen] && purpose != .recording ? try await source.capture([first], options: options) : []
        // A display may have gone while the pictures were taken.
        guard screens == environment.screens() else { throw CaptureError.failed("displays changed") }
        let freeze = { [source, options] in try await source.capture(screens.map(\.display), options: options) }
        let session = SelectionSession(
            environment: environment, screens: screens, frames: frames, windows: windows, overlays: overlays, preferences: preferences,
            purpose: purpose, freeze: freeze
        ) { [weak self] selection in
            guard let self else { return }
            self.session = nil
            self.isBusy = false
            if purpose == .translation, selection?.action != .translate { self.onTranslation?(true) }
            if let selection { self.finish(selection) }
        }
        self.session = session
        session.onText = onText
        session.begin()
        let others = screens.map(\.display).filter { $0 != first }
        guard !frames.isEmpty, !others.isEmpty else { return }
        do {
            session.add(try await source.capture(others, options: options))
        } catch {
            // Without a picture the selection still works there, on what is on screen by then.
            Log.capture.error("Other displays: \(String(describing: error), privacy: .public)")
            session.add([])
        }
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
        let center = CGPoint(x: rect.midX, y: rect.midY), windows = source.windows(), overlays = source.overlays()
        let owner = windows.first { $0.frame.contains(center) }
        return Selection(
            rect: rect, window: nil, frames: frames, displays: displays, style: preferences[Key.outputStyle], action: .copy,
            appName: owner?.appName, bundleID: owner?.bundleID,
            apps: VisibleWindows.apps(in: [rect], of: windows, overlays: overlays, first: owner))
    }

    private func finish(_ selection: Selection, remembersArea: Bool = true) {
        if remembersArea { lastArea = selection.rect }
        let loader = ContentLoader(source: source, options: options)
        switch selection.action {
        case .copy, .save: delivery.deliver(selection, using: loader)
        case .pin, .read, .translate, .scroll, .edit, .record: onOther?(selection, loader)
        }
    }
}
