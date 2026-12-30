import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@MainActor @Suite struct CameraPlaceTests {
    private let area = CGRect(x: 100, y: 50, width: 1000, height: 700)

    @Test func itBeginsNextToTheCorner() {
        let usual = CameraPlace(in: area, size: 144, corner: .bottomRight).frame
        #expect(usual == CGRect(x: 1100 - 24 - 144, y: 750 - 24 - 144, width: 144, height: 144))
        for corner in CameraCorner.allCases { #expect(CameraPlace(in: area, size: 200, corner: corner).corner == corner) }
        #expect(CameraPlace(in: area, size: 200, corner: .topLeft).origin == CGPoint(x: 124, y: 74))
    }

    @Test func itNeverLeavesTheArea() {
        var place = CameraPlace(in: area, size: 144, corner: .bottomRight)
        for point in [CGPoint(x: -500, y: 9000), CGPoint(x: 9000, y: -500), CGPoint(x: 400, y: 9000)] {
            place.move(to: point)
            #expect(area.contains(place.frame))
        }
    }

    @Test func edgesPullItToThem() {
        var place = CameraPlace(in: area, size: 144, corner: .bottomRight)
        place.move(to: CGPoint(x: 110, y: 90))
        #expect(place.settled.origin == CGPoint(x: 124, y: 74))
        place.move(to: CGPoint(x: 500, y: 740))
        #expect(place.settled.origin == CGPoint(x: 500, y: 582), "only this edge is near")
        place.move(to: CGPoint(x: 500, y: 300))
        #expect(place.settled == place)
    }

    @Test func itGrowsWhereItIs() {
        var place = CameraPlace(in: area, size: 144, corner: .bottomRight)
        place.resize(to: 300)
        #expect(place.frame.maxX == 1076 && place.frame.maxY == 726 && place.size == 300)
        place.move(to: CGPoint(x: 400, y: 200))
        let middle = CGPoint(x: place.frame.midX, y: place.frame.midY)
        place.resize(to: 200)
        #expect(place.frame.midX == middle.x && place.frame.midY == middle.y)
        place.resize(to: 5000)
        #expect(place.size == 400 && area.contains(place.frame))
        place.resize(to: 1)
        #expect(place.size == 80)
    }

    @Test(arguments: [CGSize(width: 60, height: 400), CGSize(width: 32, height: 32), CGSize(width: 5000, height: 90)])
    func smallAreasHaveRoomForIt(size: CGSize) {
        let area = CGRect(origin: CGPoint(x: -300, y: 20), size: size)
        for corner in CameraCorner.allCases {
            var place = CameraPlace(in: area, size: 144, corner: corner)
            #expect(area.contains(place.frame) && place.size >= 16)
            place.resize(to: 400)
            #expect(area.contains(place.frame))
        }
    }
}

@MainActor @Suite struct SpringCurveTests {
    @Test func itGoesFromHereToThere() {
        let curve = SpringCurve(start: CGPoint(x: 10, y: 200), end: CGPoint(x: 110, y: 200))
        #expect(abs(curve.point(at: 0).x - 10) < 0.001 && curve.point(at: SpringCurve.duration) == curve.end)
        let way = stride(from: 0, to: SpringCurve.duration, by: 0.01).map { curve.point(at: $0) }
        #expect(way.allSatisfy { $0.y == 200 })
        // A little further than the end and back again, but never far.
        let furthest = way.map { $0.x }.max() ?? 0
        #expect(furthest > 110 && furthest < 113)
        #expect(way.dropFirst(35).allSatisfy { abs($0.x - 110) < 1.5 })
    }

    @Test func itTakesTheSpeedOfTheHandAlong() {
        let still = SpringCurve(start: .zero, end: CGPoint(x: 100, y: 0))
        let thrown = SpringCurve(start: .zero, end: CGPoint(x: 100, y: 0), velocity: CGVector(dx: 1500, dy: 0))
        #expect(thrown.point(at: 0.02).x > still.point(at: 0.02).x + 15)
        #expect(thrown.point(at: 1) == still.point(at: 1))
    }
}

@MainActor @Suite struct KeyLineTests {
    private func line(_ strokes: [KeyStroke]) -> KeyLine {
        var line = KeyLine()
        for stroke in strokes { line.add(stroke) }
        return line
    }

    @Test func theSameShortcutIsCounted() {
        let undo = KeyStroke.shortcut(["⌘", "Z"])
        #expect(line([undo]).parts == [.keys(["⌘", "Z"], count: 1)] && line([undo, undo, undo]).parts == [.keys(["⌘", "Z"], count: 3)])
        #expect(line([undo, undo, .shortcut(["⌘", "S"])]).parts == [.keys(["⌘", "S"], count: 1)])
    }

    @Test func whatIsTypedRunsTogether() {
        let typed = line([.text("H"), .text("i"), .key("⌫"), .key("⌫"), .text("o"), .key("↩")])
        #expect(typed.parts == [.text("Hi"), .keys(["⌫"], count: 2), .text("o"), .keys(["↩"], count: 1)])
        #expect(line([.text("a"), .shortcut(["⌘", "C"]), .text("b")]).parts == [.text("b")], "a shortcut stands alone")
    }

    @Test func onlyTheEndOfALongTextIsShown() {
        let text = String(repeating: "abcdefghij", count: 4)
        #expect(line(text.map { KeyStroke.text(String($0)) }).parts == [.text(String(text.suffix(KeyLine.limit)))])
        let mixed = line([.key("⇥")] + text.map { KeyStroke.text(String($0)) } + [.key("↩")])
        #expect(mixed.parts == [.text(String(text.suffix(KeyLine.limit - 1))), .keys(["↩"], count: 1)])
    }

    @Test func modifiersAloneAreNoPartOfIt() {
        #expect(line([.held(["⌘"])]).isEmpty && line([.text("a"), .held(["⌘"])]).parts == [.text("a")])
    }
}

@MainActor @Suite struct DrawingBoardTests {
    private let store = TemporaryPreferences()

    private func board(patience: Double = 60) -> DrawingBoard {
        DrawingBoard(in: CGRect(x: 0, y: 0, width: 800, height: 600), preferences: store.preferences, patience: patience)
    }

    private func draw(_ tool: MarkTool, on board: DrawingBoard, at x: Double = 100) {
        board.choose(tool)
        _ = board.controller.pointerDown(at: CGPoint(x: x, y: 100))
        for step in 1...8 {
            let point = CGPoint(x: x + Double(step) * 10, y: 100 + Double(step) * 8)
            board.controller.pointerDragged(to: point, proportional: false, fromCenter: false)
        }
        board.controller.pointerUp()
    }

    private func press(_ characters: String, code: Int = 0, _ flags: NSEvent.ModifierFlags = [], on board: DrawingBoard) throws -> Bool {
        board.keyPressed(try #require(NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: characters,
            charactersIgnoringModifiers: characters, isARepeat: false, keyCode: UInt16(code))))
    }

    @Test func aColorIsThatOfAllToolsButTheMarker() {
        let board = board()
        board.choose(.pen)
        board.choose(color: 0x0A84FF)
        board.choose(.arrow)
        #expect(board.color == 0x0A84FF)
        board.choose(.highlighter)
        #expect(board.color == 0xFFD60A, "one of the colors on offer")
        board.choose(color: 0x30D158)
        board.choose(.rectangle)
        #expect(board.color == 0x0A84FF)
        // It is remembered, and the tools for screenshots do not change.
        #expect(self.board().color == 0x0A84FF && MarkStyles(store.preferences)[.pen].color == 0xFF453A)
    }

    @Test func choosingTheSameToolKeepsIt() {
        let board = board()
        board.choose(.pen)
        board.choose(.pen)
        #expect(board.tool == .pen)
    }

    @Test func marksCanBeTakenBackAndCleared() {
        let board = board()
        #expect(!board.canTakeBack)
        for tool in DrawingBoard.tools { draw(tool, on: board) }
        #expect(board.document.marks().count == 4)
        board.takeBack()
        #expect(board.document.marks().count == 3)
        board.clear()
        #expect(board.document.isEmpty() && board.canTakeBack)
        board.takeBack()
        #expect(board.document.marks().count == 3, "clearing was a step, too")
    }

    @Test func marksGoAwayByThemselves() async throws {
        let board = board(patience: 0.15)
        draw(.pen, on: board)
        try await Task.sleep(for: .seconds(0.3))
        #expect(!board.document.isEmpty(), "only if the user wants that")
        board.toggleFading()
        draw(.arrow, on: board)
        for _ in 0..<100 where !board.document.isEmpty() { try await Task.sleep(for: .milliseconds(20)) }
        #expect(board.document.isEmpty() && !board.canTakeBack && store.preferences[Key.drawingFades])
        board.toggleFading()
        draw(.pen, on: board)
        draw(.pen, on: board, at: 300)
        board.takeBack()
        #expect(board.document.marks().count == 1, "what is gone does not come back instead")
        try await Task.sleep(for: .seconds(0.3))
        #expect(board.document.marks().count == 1)
    }

    /// Otherwise it would be cut off in the middle.
    @Test func nothingGoesWhileSomebodyDraws() async throws {
        let board = board(patience: 0.1)
        board.toggleFading()
        draw(.pen, on: board)
        _ = board.controller.pointerDown(at: CGPoint(x: 10, y: 10))
        board.controller.pointerDragged(to: CGPoint(x: 60, y: 60), proportional: false, fromCenter: false)
        try await Task.sleep(for: .seconds(0.3))
        #expect(board.document.marks().count == 2)
        board.controller.pointerUp()
        for _ in 0..<100 where !board.document.isEmpty() { try await Task.sleep(for: .milliseconds(20)) }
        #expect(board.document.isEmpty())
    }

    /// Nothing is known about what is below it, so nobody could read that through a layer that is not thin.
    @Test func theMarkerCanBeSeenThrough() {
        let board = board()
        draw(.highlighter, on: board)
        let view = DrawingView(controller: board.controller, size: CGSize(width: 800, height: 600))
        view.layoutSubtreeIfNeeded()
        func all(_ layer: CALayer) -> [CALayer] { (layer.sublayers ?? []).flatMap { [$0] + all($0) } }
        let marks = (view.layer.map(all) ?? []).filter { layer in layer.sublayers?.contains { $0 is CAShapeLayer } == true && layer.opacity < 1 }
        #expect(marks.count == 1 && marks[0].opacity > 0.2 && marks[0].opacity < 0.6)
    }

    @Test func everythingHasAKey() throws {
        let board = board()
        #expect(try press("3", on: board) && board.tool == .arrow)
        #expect(try press("7", on: board) && board.color == DrawingBoard.colors[2].value)
        draw(.pen, on: board)
        #expect(try press("z", .command, on: board) && board.document.isEmpty())
        draw(.pen, on: board)
        #expect(try press("", code: 51, on: board) && board.document.isEmpty())
        #expect(try press("f", on: board) && board.fades)
        #expect(try !press("x", on: board) && !press("0", on: board) && !press("c", .command, on: board))
    }
}
