import AppKit
import ScreenshotKit
import Synchronization
import Testing
@testable import ScreenshotAgent

/// Something from the menu bar is open when the shortcut is pressed. It `closes` when a selection opens. The window behind it is gone by
/// the time somebody wants a picture of it alone.
private nonisolated final class MenuBarSource: ScreenSource {
    private let inFront: Mutex<[WindowInfo]>
    private let closes: Bool

    init(_ popOver: WindowInfo, closes: Bool) {
        inFront = Mutex([popOver])
        self.closes = closes
    }

    func capture(_ displays: [Display], options: CaptureOptions) async throws -> [Frame] {
        let frames = try await FakeSource().capture(displays, options: options)
        if closes { inFront.withLock { $0 = [] } }
        return frames
    }

    func capture(window: CGWindowID, options: CaptureOptions) async throws -> WindowShot { throw CaptureError.windowGone }
    func windows() -> [WindowInfo] { [FakeSource.window] }
    func overlays() -> [WindowInfo] { inFront.withLock { $0 } }
}

/// From the shortcut to what is known about the picture.
@Suite(.serialized) struct CaptureControllerTests {
    private let store = TemporaryPreferences()
    private let folder = TemporaryFolder()
    private let delivery: ImageDelivery

    init() {
        let preferences = store.preferences
        preferences[Key.showThumbnail] = false
        delivery = ImageDelivery(
            preferences: preferences, encoder: FailingEncoder(), thumbnails: ThumbnailStack(preferences: preferences),
            pasteboard: NSPasteboard(name: NSPasteboard.Name("screenshot-tests-capture")), recent: RecentFiles(root: folder.url))
    }

    private func controller(_ source: any ScreenSource) -> CaptureController {
        let environment = CaptureEnvironment(
            screens: { [SelectionScreen(display: FakeSource.left, windowFrame: FakeSource.left.frame)] }, pointer: { CGPoint(x: 100, y: 100) },
            present: { _, _ in })
        return CaptureController(source: source, preferences: store.preferences, delivery: delivery, environment: environment)
    }

    /// The windows of the made-up display belong to nobody, so somebody who is running lends a name.
    private func somebody() throws -> (name: String, popOver: WindowInfo) {
        let app = try #require(NSWorkspace.shared.runningApplications.first { $0.bundleIdentifier != nil })
        let popOver = WindowInfo(id: 9, frame: CGRect(x: 180, y: 0, width: 120, height: 200), appName: nil, processID: app.processIdentifier)
        return (try #require(app.bundleIdentifier), popOver)
    }

    /// The apps in the picture of whatever `choose` selects.
    private func apps(_ popOver: WindowInfo, _ choose: (SelectionSession) throws -> Void) async throws -> [String] {
        let captures = controller(MenuBarSource(popOver, closes: true))
        var decided: (selection: Selection, loader: ContentLoader)?
        captures.onOther = { decided = ($0, $1) }
        captures.start(.translation)
        #expect(await eventually { captures.currentSession != nil })
        try choose(try #require(captures.currentSession))
        let (selection, loader) = try #require(decided)
        #expect(selection.action == .translate)
        return try await loader.load(selection).apps
    }

    private func mouse(_ type: NSEvent.EventType) throws -> NSEvent {
        try #require(NSEvent.mouseEvent(
            with: type, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
    }

    @Test func whatWasOpenWhenTheScreenFrozeCounts() async throws {
        let (name, popOver) = try somebody()
        let display = try await apps(popOver) { session in
            let event = try #require(NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: "\r",
                charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: UInt16(KeyCode.returnKey)))
            _ = session.keyPressed(event)
        }
        #expect(display == [name])
        // The picture of the window is cut out of the frozen one, with what was in front of it.
        let window = try await apps(popOver) { session in
            session.pointerMoved(try mouse(.mouseMoved))
            session.pointerDown(try mouse(.leftMouseDown))
            session.pointerUp(try mouse(.leftMouseUp))
        }
        #expect(window == [name])
    }

    @Test func aWholeDisplayShowsWhatIsOpenAsWell() async throws {
        let (name, popOver) = try somebody()
        var kept: [String]?
        delivery.onCapture = { content, _ in
            kept = content.apps
            return nil
        }
        controller(MenuBarSource(popOver, closes: false)).start(.screen)
        #expect(await eventually { kept != nil })
        #expect(kept == [name])
    }

    /// Whoever asks from outside has to wait until this is so.
    @Test func itIsBusyFromTheShortcutToTheDecision() async {
        let captures = controller(FakeSource())
        #expect(captures.isIdle)
        captures.start(.area)
        #expect(!captures.isIdle)
        #expect(await eventually { captures.currentSession != nil })
        #expect(!captures.isIdle)
        captures.start(.area)
        #expect(captures.isIdle)
    }
}
