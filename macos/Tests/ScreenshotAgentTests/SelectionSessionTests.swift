import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

private nonisolated struct FakeReader: TextReading {
    var secrets: [FoundSecret]

    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult { ReadResult(secrets: secrets) }
}

@MainActor @Suite(.serialized) struct SelectionSessionTests {
    private final class Hand {
        var point = CGPoint(x: 100, y: 100)
        var isFinished = false
        var selection: Selection?
    }

    private let store = TemporaryPreferences()
    private let hand = Hand()

    private func session(for purpose: SelectionSession.Purpose = .image, secrets: [FoundSecret] = []) async throws -> SelectionSession {
        let displays = [FakeSource.left, FakeSource.right], hand = hand
        let environment = CaptureEnvironment(
            screens: { displays.map { SelectionScreen(display: $0, windowFrame: $0.frame) } }, pointer: { hand.point }, present: { _, _ in })
        let session = SelectionSession(
            environment: environment, screens: environment.screens(), frames: try await FakeSource().capture(displays, options: CaptureOptions()),
            windows: FakeSource().windows(), preferences: store.preferences, purpose: purpose,
            secrets: SecretFinder(reader: FakeReader(secrets: secrets))) {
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

    private func drag(_ session: SelectionSession, from start: CGPoint, to end: CGPoint) {
        hand.point = start
        session.pointerDown(mouse(.leftMouseDown))
        for step in 1...6 {
            let part = CGFloat(step) / 6
            hand.point = CGPoint(x: start.x + (end.x - start.x) * part, y: start.y + (end.y - start.y) * part)
            session.pointerDragged(mouse(.leftMouseDragged))
        }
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

    @Test func textIsTakenAtOnce() async throws {
        let dragged = try await session(for: .text)
        #expect(!dragged.keyPressed(key(8, "c")) && !dragged.keyPressed(key(46, "m")) && !dragged.keyPressed(key(44, "?")))
        drag(dragged, from: CGPoint(x: 20, y: 30), to: CGPoint(x: 220, y: 130))
        #expect(try #require(hand.selection).action == .read)
        #expect(hand.selection?.rect == CGRect(x: 20, y: 30, width: 200, height: 100))

        let clicked = try await session(for: .text)
        click(clicked, at: CGPoint(x: 100, y: 100))
        #expect(clicked.isOver && hand.selection?.action == .read && hand.selection?.window == FakeSource.window)

        let changed = try await session()
        var isAnnounced = false
        changed.onText = { isAnnounced = true }
        #expect(changed.keyPressed(key(31, "o")) && changed.purpose == .text && isAnnounced)
        drag(changed, from: CGPoint(x: 20, y: 30), to: CGPoint(x: 120, y: 60))
        #expect(changed.isOver && hand.selection?.action == .read)

        let undecided = try await session()
        #expect(undecided.keyPressed(key(31, "o")) && undecided.keyPressed(key(31, "o")) && undecided.purpose == .image)
        click(undecided, at: CGPoint(x: 100, y: 100))
        #expect(!undecided.isOver && undecided.keyPressed(key(31, "o")) && hand.selection?.action == .read)

        let whole = try await session(for: .text)
        _ = whole.keyPressed(key(KeyCode.returnKey))
        #expect(whole.isOver && hand.selection?.action == .read && hand.selection?.rect == FakeSource.left.frame)
    }

    @Test func whatIsToBeTranslatedIsTakenAtOnce() async throws {
        let dragged = try await session(for: .translation)
        drag(dragged, from: CGPoint(x: 20, y: 30), to: CGPoint(x: 220, y: 130))
        #expect(try #require(hand.selection).action == .translate)
        #expect(hand.selection?.rect == CGRect(x: 20, y: 30, width: 200, height: 100))

        // T turns a capture into a translation and back again, and O turns that into text.
        let changed = try await session()
        var announced = 0
        changed.onText = { announced += 1 }
        #expect(changed.keyPressed(key(17, "t")) && changed.purpose == .translation && announced == 1)
        #expect(changed.keyPressed(key(17, "t")) && changed.purpose == .image && announced == 1)
        #expect(changed.keyPressed(key(17, "t")) && changed.keyPressed(key(31, "o")) && changed.purpose == .text)
        #expect(changed.keyPressed(key(17, "t")))
        _ = changed.keyPressed(key(KeyCode.returnKey))
        #expect(changed.isOver && hand.selection?.action == .translate && hand.selection?.rect == FakeSource.left.frame)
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

    @Test func marksComeWithTheSelection() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        #expect(session.keyPressed(key(18, "1")))
        drag(session, from: CGPoint(x: 80, y: 80), to: CGPoint(x: 180, y: 140))
        #expect(session.marks?.isEmpty == false)
        _ = session.keyPressed(key(KeyCode.returnKey))
        let selection = try #require(hand.selection)
        #expect(selection.marks?.marks().count == 1 && selection.window == FakeSource.window)
    }

    @Test func withoutMarksThereIsNoDocument() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(18, "1"))
        _ = session.keyPressed(key(1, "s"))
        #expect(try #require(hand.selection).marks == nil)
    }

    @Test func escapeDoesNotLoseMarksAtOnce() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(18, "1"))
        drag(session, from: CGPoint(x: 80, y: 80), to: CGPoint(x: 180, y: 140))
        // The selected mark, then the tool, then the warning, then the end.
        for _ in 0..<3 {
            _ = session.keyPressed(key(KeyCode.escape))
            #expect(!hand.isFinished)
        }
        _ = session.keyPressed(key(KeyCode.escape))
        #expect(hand.isFinished && hand.selection == nil)
    }

    @Test func aStrayClickKeepsMarks() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(19, "2"))
        drag(session, from: CGPoint(x: 80, y: 80), to: CGPoint(x: 180, y: 140))
        click(session, at: CGPoint(x: 350, y: 280))
        #expect(session.marks?.isEmpty == false)
    }

    @Test(arguments: [("p", Selection.Action.pin), ("o", .read), ("t", .translate), ("l", .scroll), ("e", .edit)])
    func lettersDecide(letter: String, action: Selection.Action) async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        #expect(session.keyPressed(key(0, letter)))
        #expect(try #require(hand.selection).action == action)
    }

    @Test func whatIsSensitiveIsCovered() async throws {
        let found = CGRect(x: 20, y: 20, width: 100, height: 30)
        let session = try await session(secrets: [FoundSecret(kind: .email, areas: [found, found.offsetBy(dx: 0, dy: 40)])])
        click(session, at: CGPoint(x: 100, y: 100))
        _ = session.keyPressed(key(28, "8"))
        session.coverSecrets()
        for _ in 0..<1_000 where session.marks?.isEmpty != false { try await Task.sleep(for: .milliseconds(10)) }
        let document = try #require(session.marks?.controller.document), window = FakeSource.window.frame
        #expect(document.marks().count == 2 && document.selection() == nil)
        // Pixels of the region that was read, at two for each point.
        #expect(document.hit(at: MarkPoint(CGPoint(x: window.minX + 35, y: window.minY + 17)), reach: 1) != nil)
        #expect(document.hit(at: MarkPoint(CGPoint(x: window.minX + 35, y: window.minY + 60)), reach: 1) == nil)
    }

    @Test func shiftAddsAnotherArea() async throws {
        let session = try await session()
        drag(session, from: CGPoint(x: 10, y: 10), to: CGPoint(x: 60, y: 60))
        hand.point = CGPoint(x: 200, y: 200)
        let shifted = NSEvent.mouseEvent(
            with: .leftMouseDown, location: .zero, modifierFlags: .shift, timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0,
            clickCount: 1, pressure: 1)!
        session.pointerDown(shifted)
        hand.point = CGPoint(x: 260, y: 240)
        session.pointerDragged(mouse(.leftMouseDragged))
        session.pointerUp(mouse(.leftMouseUp))
        _ = session.keyPressed(key(KeyCode.returnKey))
        let selection = try #require(hand.selection)
        #expect(selection.others == [CGRect(x: 10, y: 10, width: 50, height: 50)])
        #expect(selection.rect == CGRect(x: 200, y: 200, width: 60, height: 40))
    }

    @Test func theKeysAreShownWhileTheQuestionMarkIsHeld() async throws {
        let session = try await session()
        let isShown = { session.views.contains { $0.subviews.contains { $0 is KeySheet } } }
        _ = session.keyPressed(key(44, "?", .shift))
        #expect(isShown())
        // Shift may be released first.
        session.keyReleased(NSEvent.keyEvent(
            with: .keyUp, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: "/",
            charactersIgnoringModifiers: "/", isARepeat: false, keyCode: 44)!)
        #expect(!isShown() && !hand.isFinished)
    }

    @Test func theRulerMeasures() async throws {
        let session = try await session()
        hand.point = CGPoint(x: 100, y: 100)
        session.pointerMoved(mouse(.mouseMoved))
        #expect(session.keyPressed(key(46, "m")) && session.isMeasuring)
        // The whole display has one color.
        #expect(session.readout == "800 × 600")
        _ = session.keyPressed(key(KeyCode.escape))
        #expect(!session.isMeasuring && !hand.isFinished)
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

    // MARK: Without a mouse

    private func press(_ session: SelectionSession, _ code: Int, _ characters: String = "", _ flags: NSEvent.ModifierFlags = []) {
        #expect(session.keyPressed(key(code, characters, flags)), "\(code) \(characters)")
    }

    @Test func spacePressedTwiceTakesWhatIsFramed() async throws {
        let session = try await session()
        hand.point = CGPoint(x: 100, y: 100)
        session.pointerMoved(mouse(.mouseMoved))
        press(session, KeyCode.space, " ")
        #expect(session.stage == .drawing)
        press(session, KeyCode.space, " ")
        #expect(session.stage == .selected && session.model.rect == FakeSource.window.frame)
        press(session, KeyCode.returnKey)
        #expect(hand.selection?.window == FakeSource.window)
    }

    /// The mouse button is still down, and nothing may be taken behind its back.
    @Test func spaceMovesWhatTheMouseDraws() async throws {
        let session = try await session()
        hand.point = CGPoint(x: 100, y: 100)
        session.pointerDown(mouse(.leftMouseDown))
        hand.point = CGPoint(x: 160, y: 100)
        session.pointerDragged(mouse(.leftMouseDragged))
        press(session, KeyCode.space, " ")
        #expect(session.stage == .drawing && session.isRelocating)
        session.cancel()
    }

    @Test func tabGoesToTheToolsAndBack() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        press(session, KeyCode.tab, "\t")
        let first = try #require(session.chrome.bar.buttons.first), second = session.chrome.bar.buttons[1]
        #expect(first.hasKeyboard)
        press(session, KeyCode.right)
        #expect(second.hasKeyboard && session.model.rect == FakeSource.window.frame, "the area stays where it is")
        press(session, KeyCode.escape)
        #expect(!session.chrome.hasKeyboard && !hand.isFinished)
        press(session, KeyCode.tab, "\t", .shift)
        #expect(session.chrome.hasKeyboard)
        press(session, KeyCode.tab, "\t")
        #expect(!session.chrome.hasKeyboard)
        // Letters mean the same wherever the keyboard is.
        press(session, KeyCode.tab, "\t")
        press(session, 1, "s")
        #expect(hand.selection?.action == .save)
    }

    @Test func somethingIsDrawnAndChangedWithTheKeyboardAlone() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        press(session, 19, "2")
        for _ in 0..<2 { press(session, KeyCode.space, " ") }
        let controller = try #require(session.marks?.controller), window = FakeSource.window.frame
        #expect(controller.marks.count == 2 && controller.marks.allSatisfy { window.contains($0.area) })
        let before = try #require(controller.marks.last).area
        press(session, KeyCode.right, "", .command)
        #expect(controller.marks.last?.area.width == before.width + 0.5 && session.model.rect == window, "a pixel, and only of the mark")
        // From the last mark to its options, to the tools, and to the area. Then to the first mark.
        press(session, KeyCode.tab, "\t")
        #expect(session.chrome.options.buttons.contains { $0.hasKeyboard } && controller.document.selection() != nil)
        press(session, KeyCode.tab, "\t")
        #expect(session.chrome.bar.buttons.contains { $0.hasKeyboard })
        press(session, KeyCode.tab, "\t")
        #expect(!session.chrome.hasKeyboard && controller.document.selection() == nil)
        press(session, KeyCode.tab, "\t")
        #expect(controller.document.selection()?.id == controller.marks.first?.id)
        // And one step back is the area again.
        press(session, KeyCode.tab, "\t", .shift)
        #expect(controller.document.selection() == nil && !session.chrome.hasKeyboard)
        press(session, KeyCode.returnKey)
        #expect(hand.selection?.marks?.marks().count == 2)
    }

    @Test func aColorIsPickedWithTheKeyboard() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        press(session, 18, "1")
        press(session, 34, "i")
        #expect(session.isPickingColor)
        press(session, KeyCode.returnKey)
        // The whole display is red.
        #expect(!session.isPickingColor && !hand.isFinished && session.marks?.controller.style?.color == 0xFF0000)
    }

    @Test func voiceOverFindsWhatCanBeTaken() async throws {
        let session = try await session()
        func elements(_ index: Int) -> [DrawnElement] {
            (session.views[index].accessibilityChildren() ?? []).compactMap { $0 as? DrawnElement }
        }
        let found = elements(0)
        #expect(found.map { $0.accessibilityLabel() } == ["Notes", "history.kind.display"])
        #expect(elements(1).count == 1, "no window is over there")
        #expect(found[0].accessibilityPerformPress() && session.model.rect == FakeSource.window.frame)
        let area = elements(0)
        #expect(area.map { $0.accessibilityLabel() } == ["history.kind.selection"] && area[0].accessibilityRole() == .layoutItem)
        #expect(elements(1).isEmpty)
        session.cancel()
    }

    @Test func theSizeAndTheStyleCanBePressed() async throws {
        let session = try await session()
        click(session, at: CGPoint(x: 100, y: 100))
        let words = try #require(session.chrome.badge.accessibilityChildren()).compactMap { $0 as? DrawnElement }
        #expect(words.map { $0.accessibilityValue() as? String } == ["400 × 300", "style.transparent"])
        #expect(words[1].accessibilityPerformPress() && session.style == .backdrop)
        press(session, 2, "d")
        #expect(session.chrome.badge.isTyping)
        session.cancel()
    }

    @Test func whatOthersSeeIsSaid() async throws {
        let ear = Ear()
        try await ear.listen {
            let session = try await session()
            #expect(ear.empty().isEmpty)
            press(session, 17, "t")
            press(session, 17, "t")
            #expect(ear.empty() == ["translate.hint", "selection.window"])
            hand.point = CGPoint(x: 100, y: 100)
            session.pointerMoved(mouse(.mouseMoved))
            #expect(ear.empty().isEmpty, "not for every pixel")
            press(session, KeyCode.tab, "\t")
            #expect(ear.empty() == ["history.kind.display, access.size"])
            press(session, KeyCode.tab, "\t", .shift)
            click(session, at: CGPoint(x: 100, y: 100))
            #expect(ear.empty() == ["Notes, access.size", "selection.announce"])
            press(session, 3, "f")
            #expect(ear.empty() == ["style.backdrop"])
            // While a key is held down nothing is said, and afterwards only what has come of it.
            for _ in 0..<5 { press(session, KeyCode.right, "", .command) }
            #expect(ear.empty().isEmpty)
            #expect(await eventually { !ear.words.isEmpty })
            #expect(ear.empty() == ["selection.announce"])
            session.cancel()
        }
    }

    @Test func allKeysAreReadOut() async throws {
        let session = try await session(), ear = Ear()
        ear.listen { _ = session.keyPressed(key(44, "?", .shift)) }
        #expect(ear.words.count == 1 && ear.words[0].contains("Return: action.copy") && ear.words[0].contains("Tab: keys.level"))
        session.cancel()
    }
}
