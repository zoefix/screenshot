import AppKit
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Canvas
@testable import ScreenshotAgent

/// Drawing on the screen without a mouse.
@Suite struct DrawingKeyboardTests {
    private let store = TemporaryPreferences()

    private func board(patience: Double = 60) -> DrawingBoard {
        let board = DrawingBoard(in: CGRect(x: 0, y: 0, width: 800, height: 600), preferences: store.preferences, patience: patience)
        board.controller.room = { CGRect(x: 0, y: 0, width: 800, height: 600) }
        board.choose(.arrow)
        return board
    }

    private func press(_ code: Int, _ characters: String = "", _ flags: NSEvent.ModifierFlags = [], on board: DrawingBoard) throws -> Bool {
        board.keyPressed(try keyPress(code, characters, flags))
    }

    @Test func somethingIsPutDownMovedAndMadeLarger() throws {
        let board = board()
        #expect(try press(KeyCode.space, " ", on: board))
        let before = try #require(board.controller.marks.first).area
        #expect(try press(KeyCode.right, on: board) && press(KeyCode.right, "", .command, on: board))
        let after = try #require(board.controller.marks.first).area
        #expect(after.minX == before.minX + 1 && after.width == before.width + 1)
        // The first Escape lets go of it, and only the next one would end drawing.
        #expect(try press(KeyCode.escape, on: board) && board.document.selection() == nil && !board.document.isEmpty())
        #expect(try !press(KeyCode.right, on: board), "there is nothing to move any more")
    }

    @Test func tabGoesAroundAndDeleteOnlyMeansOne() throws {
        let board = board()
        for _ in 0..<2 { #expect(try press(KeyCode.space, " ", on: board)) }
        let ids = board.controller.marks.map(\.id)
        #expect(try press(KeyCode.tab, "\t", on: board) && board.document.selection() == nil, "behind the last one")
        #expect(try press(KeyCode.tab, "\t", on: board) && board.document.selection()?.id == ids[0])
        #expect(try press(51, on: board) && board.controller.marks.map(\.id) == [ids[1]])
        #expect(try press(51, on: board) && board.document.isEmpty(), "without a selection it clears everything")
        #expect(try !press(KeyCode.tab, "\t", on: board))
    }

    /// Otherwise it would be gone before anybody has moved it to its place.
    @Test func nothingFadesWhileSomebodyIsNotDoneWithIt() async throws {
        let board = board(patience: 0.1)
        board.toggleFading()
        #expect(try press(KeyCode.space, " ", on: board))
        try await Task.sleep(for: .seconds(0.4))
        #expect(!board.document.isEmpty())
        #expect(try press(KeyCode.escape, on: board))
        #expect(await eventually { board.document.isEmpty() })
    }

    @Test func aColorIsAlsoForWhatIsSelected() throws {
        let board = board(), blue = try #require(DrawingBoard.colors.firstIndex { $0.key == "blue" })
        #expect(try press(KeyCode.space, " ", on: board) && press(0, String(DrawingBoard.tools.count + blue + 1), on: board))
        #expect(board.document.selection()?.style.color == DrawingBoard.colors[blue].value)
    }

    @Test func whatOthersSeeIsSaid() throws {
        let board = board(), ear = Ear()
        try ear.listen {
            for key in ["1", "5", "f"] { _ = try press(0, key, on: board) }
            #expect(ear.empty() == ["marks.tool.pen", "marks.color.red", "access.on"])
            board.clear()
            #expect(ear.empty() == ["record.draw.clear"])
        }
    }

    /// It would be in the movie.
    @Test func nothingButTheMarksIsPainted() {
        let board = board(), view = DrawingView(controller: board.controller, size: CGSize(width: 800, height: 600))
        view.layoutSubtreeIfNeeded()
        #expect(board.controller.perform(.place) && board.document.selection() != nil)
        view.refresh()
        func all(_ layer: CALayer) -> [CALayer] { (layer.sublayers ?? []).flatMap { [$0] + all($0) } }
        #expect((view.layer.map(all) ?? []).allSatisfy { $0.borderWidth == 0 }, "only handles have a border")
        view.host.release()
    }
}
