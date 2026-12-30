import ScreenshotCore
import Testing

@Suite struct MarkDocumentTests {
    private let noKeys = MarkModifiers(proportional: false, fromCenter: false)

    @discardableResult
    private func draw(
        _ tool: MarkTool, in document: MarkDocument, from start: MarkPoint, to end: MarkPoint
    ) throws -> UInt64 {
        document.begin(tool: tool, style: markStyle(tool: tool), at: start)
        document.drag(to: end, modifiers: noKeys)
        return try #require(document.finish())
    }

    @Test func saysWhatToPaint() throws {
        let document = MarkDocument()
        var style = markStyle(tool: .rectangle)
        style.color = 0x0A84FF
        style.fill = .solid
        document.begin(tool: .rectangle, style: style, at: MarkPoint(x: 10, y: 20))
        document.drag(to: MarkPoint(x: 110, y: 80), modifiers: noKeys)
        #expect(document.isDragging() && document.selection() == nil)
        let id = try #require(document.finish())

        let mark = try #require(document.marks().first)
        #expect(mark.id == id && mark.level == .normal)
        #expect(mark.area == MarkArea(x: -2, y: 8, width: 124, height: 84), "with room for the shadow")
        guard case .fill(let path, let color, let opacity, let multiply, let shadow) = mark.commands.first else {
            Issue.record("\(mark.commands)")
            return
        }
        #expect(color == 0x0A84FF && opacity == 1 && !multiply && shadow)
        #expect(path.steps.last == .close && !path.evenOdd)
    }

    @Test func changesMarksAndTakesItBack() throws {
        let document = MarkDocument(), corner = MarkPoint(x: 200, y: 160)
        let id = try draw(.ellipse, in: document, from: MarkPoint(x: 100, y: 100), to: corner)
        #expect(document.selection()?.handles.count == 8)
        #expect(document.hit(at: corner, reach: 5) == MarkHit(id: id, part: .handle(index: 4)))
        document.select(id: nil)
        #expect(document.hit(at: MarkPoint(x: 100, y: 130), reach: 5) == MarkHit(id: id, part: .body))
        #expect(document.hit(at: MarkPoint(x: 150, y: 130), reach: 5) == nil, "it is hollow")

        document.select(id: id)
        document.grab(part: .handle(index: 4), at: corner)
        document.drag(to: MarkPoint(x: 220, y: 170), modifiers: noKeys)
        #expect(document.finish() == nil)
        document.nudge(dx: 1, dy: -1)
        var style = markStyle(tool: .ellipse)
        style.fill = .tinted
        document.restyle(style: style)
        #expect(document.selection()?.area == MarkArea(x: 101, y: 99, width: 120, height: 70))
        #expect(document.selection()?.style.fill == .tinted)
        for _ in 0..<3 { #expect(document.undo()) }
        #expect(document.selection()?.area == MarkArea(x: 100, y: 100, width: 100, height: 60))
        #expect(document.redo() && document.canUndo() && document.canRedo())

        let copy = try #require(document.duplicate(id: id))
        document.delete(id: id)
        #expect(document.marks().count == 1 && document.marks().first?.id == copy)
        document.clear()
        #expect(document.isEmpty() && !document.canRedo())
    }

    @Test func writesText() throws {
        let document = MarkDocument()
        let id = try draw(.text, in: document, from: MarkPoint(x: 100, y: 50), to: MarkPoint(x: 100, y: 50))
        #expect(document.text(id: id) == "" && document.isEmpty() && !document.canUndo())
        document.setText(id: id, text: "圖片 👍", width: 70, height: 24)
        let command = document.marks().first?.commands.first
        guard case .text(let area, let text, let size, _, let alignment, let shadow) = command else {
            Issue.record("\(String(describing: command))")
            return
        }
        #expect(area == MarkArea(x: 100, y: 38, width: 70, height: 24) && text == "圖片 👍")
        #expect(size == 20 && alignment == .leading && shadow)
        document.measure(id: id, width: 90, height: 24)
        #expect(document.selection()?.area.width == 90)
        document.setText(id: id, text: "", width: 0, height: 0)
        #expect(document.marks().isEmpty && document.undo() && document.text(id: id) == "圖片 👍")
    }

    @Test func savesMarksAndFrame() throws {
        let document = MarkDocument.forPicture(width: 400, height: 250)
        for tool in [MarkTool.redaction, .spotlight, .pen] {
            try draw(tool, in: document, from: MarkPoint(x: 10, y: 20), to: MarkPoint(x: 110, y: 80))
        }
        let crop = MarkArea(x: 10, y: 0, width: 100, height: 400)
        document.rotate()
        document.flip()
        document.crop(area: crop)

        let read = try MarkDocument.fromJson(text: document.toJson())
        #expect(read.frame() == MarkFrame(width: 400, height: 250, turns: 1, flipped: true, crop: crop))
        let expected = document.marks().map(\.commands), actual = read.marks().map(\.commands)
        #expect(actual == expected && actual.count == 2)
        let hole = try #require(document.veil()), again = try #require(read.veil())
        #expect(again.holes == hole.holes && again.opacity == 0.5 && again.revision != hole.revision)
        #expect(!read.canUndo())
        for text in ["", "{}", #"{"version":2,"marks":[]}"#] {
            #expect(throws: MarkError.self) { try MarkDocument.fromJson(text: text) }
        }
    }

    @Test func placesTheSameMarksOnAPicture() throws {
        let document = MarkDocument()
        let id = try draw(.stamp, in: document, from: MarkPoint(x: 130, y: 120), to: MarkPoint(x: 130, y: 120))
        let placed = document.placed(dx: -100, dy: -90.5, width: 300, height: 200)
        placed.select(id: id)
        #expect(placed.selection()?.area == MarkArea(x: 10, y: 9.5, width: 40, height: 40))
        let whole = MarkArea(x: 0, y: 0, width: 300, height: 200)
        #expect(placed.frame() == MarkFrame(width: 300, height: 200, turns: 0, flipped: false, crop: whole))
        #expect(!placed.canUndo())
        #expect(document.frame() == nil && document.selection()?.area.x == 110)
    }
}
