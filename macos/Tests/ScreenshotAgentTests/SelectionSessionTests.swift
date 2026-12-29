import AppKit
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@MainActor @Suite(.serialized) struct SelectionSessionTests {
    private final class Hand {
        var point = CGPoint(x: 100, y: 100)
        var isFinished = false
        var selection: Selection?
    }

    private let store = TemporaryPreferences()
    private let hand = Hand()

    private func session() async throws -> SelectionSession {
        let displays = [FakeSource.left, FakeSource.right], hand = hand
        let environment = CaptureEnvironment(
            screens: { displays.map { SelectionScreen(display: $0, windowFrame: $0.frame) } }, pointer: { hand.point }, present: { _, _ in })
        let session = SelectionSession(
            environment: environment, screens: environment.screens(), frames: try await FakeSource().capture(displays, options: CaptureOptions()),
            windows: FakeSource().windows(), preferences: store.preferences) {
                hand.isFinished = true
                hand.selection = $0
            }
        session.begin()
        return session
    }

    private func mouse(_ type: NSEvent.EventType, clicks: Int = 1) -> NSEvent {
        NSEvent.mouseEvent(
            with: type, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: clicks,
            pressure: 1)!
    }

    private func key(_ code: Int, _ characters: String = "", _ flags: NSEvent.ModifierFlags = []) -> NSEvent {
        NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: characters,
            charactersIgnoringModifiers: characters, isARepeat: false, keyCode: UInt16(code))!
    }

    private func click(_ session: SelectionSession, at point: CGPoint) {
        hand.point = point
        session.pointerMoved(mouse(.mouseMoved))
        session.pointerDown(mouse(.leftMouseDown))
        session.pointerUp(mouse(.leftMouseUp))
    }

    @Test func aClickTakesTheWindowAndReturnCopiesIt() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        #expect(session.keyPressed(key(KeyCode.returnKey)))
        let selection = try #require(hand.selection)
        #expect(selection.window == FakeSource.window && selection.rect == FakeSource.window.frame)
        #expect(selection.action == .copy && selection.appName == "Notes" && selection.frames.count == 1)
    }

    @Test func movingAWindowSelectionTurnsItIntoAnArea() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(KeyCode.right))
        _ = session.keyPressed(key(1, "s"))
        let selection = try #require(hand.selection)
        #expect(selection.window == nil && selection.action == .save && selection.rect.minX == 50.5)
    }

    @Test func draggingSelectsAnAreaOverBothDisplays() async throws {
        let session = try await session()
        hand.point = CGPoint(x: 300, y: 50)
        session.pointerDown(mouse(.leftMouseDown))
        hand.point = CGPoint(x: 500, y: 150)
        session.pointerDragged(mouse(.leftMouseDragged))
        session.pointerDragged(mouse(.leftMouseDragged))
        session.pointerUp(mouse(.leftMouseUp))
        _ = session.keyPressed(key(8, "c", .command))
        let selection = try #require(hand.selection)
        #expect(selection.rect == CGRect(x: 300, y: 50, width: 200, height: 100) && selection.frames.count == 2)
    }

    @Test func tabReachesTheWholeDisplay() async throws {
        let session = try await session()
        hand.point = CGPoint(x: 100, y: 100)
        session.pointerMoved(mouse(.mouseMoved))
        _ = session.keyPressed(key(KeyCode.tab, "\t"))
        session.pointerDown(mouse(.leftMouseDown))
        session.pointerUp(mouse(.leftMouseUp))
        _ = session.keyPressed(key(KeyCode.returnKey))
        #expect(try #require(hand.selection).rect == FakeSource.left.frame)
    }

    @Test func escapeGivesUp() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(KeyCode.escape))
        #expect(hand.isFinished && hand.selection == nil)
    }

    @Test func aRightClickGoesOneStepBack() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        session.stepBack()
        #expect(!hand.isFinished)
        session.stepBack()
        #expect(hand.isFinished && hand.selection == nil)
    }

    @Test func theStyleCanBeChangedForOneImage() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(3, "f"))
        _ = session.keyPressed(key(KeyCode.returnKey))
        #expect(try #require(hand.selection).style == .backdrop)
        #expect(store.preferences[Key.outputStyle] == .transparent)
    }

    @Test func otherDisplaysJoinOnceTheirPicturesAreThere() async throws {
        let displays = [FakeSource.left, FakeSource.right], hand = hand
        var covered: [CGDirectDisplayID] = []
        let environment = CaptureEnvironment(
            screens: { displays.map { SelectionScreen(display: $0, windowFrame: $0.frame) } }, pointer: { hand.point },
            present: { panel, _ in covered.append(panel.content.display.id) })
        let frames = try await FakeSource().capture(displays, options: CaptureOptions())
        let session = SelectionSession(
            environment: environment, screens: environment.screens(), frames: [frames[0]], windows: [], preferences: store.preferences
        ) { hand.selection = $0 }
        session.begin()
        #expect(covered == [FakeSource.left.id] && !session.isComplete)
        session.add([frames[1]])
        #expect(covered == [FakeSource.left.id, FakeSource.right.id] && session.isComplete)
        hand.point = CGPoint(x: 300, y: 50)
        session.pointerDown(mouse(.leftMouseDown))
        hand.point = CGPoint(x: 500, y: 150)
        session.pointerDragged(mouse(.leftMouseDragged))
        session.pointerUp(mouse(.leftMouseUp))
        _ = session.keyPressed(key(KeyCode.returnKey))
        #expect(try #require(hand.selection).frames.count == 2)
    }

    @Test func aDisplayWithoutAPictureIsCoveredAnyway() async throws {
        let displays = [FakeSource.left, FakeSource.right], hand = hand
        var covered = 0
        let environment = CaptureEnvironment(
            screens: { displays.map { SelectionScreen(display: $0, windowFrame: $0.frame) } }, pointer: { hand.point }, present: { _, _ in covered += 1 })
        let session = SelectionSession(
            environment: environment, screens: environment.screens(),
            frames: try await FakeSource().capture([FakeSource.left], options: CaptureOptions()), windows: [], preferences: store.preferences
        ) { hand.selection = $0 }
        session.begin()
        session.add([])
        #expect(covered == 2 && session.isComplete)
        hand.point = CGPoint(x: 500, y: 100)
        _ = session.keyPressed(key(KeyCode.returnKey))
        session.cancel()
    }

    @Test func aDoubleClickInsideCopies() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        session.pointerDown(mouse(.leftMouseDown, clicks: 2))
        #expect(try #require(hand.selection).action == .copy)
    }
}
