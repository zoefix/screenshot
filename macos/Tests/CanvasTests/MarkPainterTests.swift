import CoreGraphics
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Canvas

@Suite struct MarkPainterTests {
    private func document(_ tool: MarkTool, from start: CGPoint, to end: CGPoint, _ change: (inout MarkStyle) -> Void = { _ in }) -> MarkDocument {
        let document = MarkDocument()
        var style = markStyle(tool: tool)
        change(&style)
        document.begin(tool: tool, style: style, at: MarkPoint(start))
        document.drag(to: MarkPoint(end), modifiers: MarkModifiers(proportional: false, fromCenter: false))
        #expect(document.finish() != nil)
        return document
    }

    @Test func nothingDrawnChangesNothing() throws {
        let result = try flattened(MarkDocument())
        #expect(result.color(100, 30) == 0xFFFFFF && result.color(0, 80) == 0x000000)
    }

    @Test func marksLandWhereTheyWereDrawn() throws {
        let box = document(.rectangle, from: CGPoint(x: 40, y: 20), to: CGPoint(x: 100, y: 60)) { $0.fill = .solid }
        let result = try flattened(box)
        #expect(result.color(70, 40) == 0xFF453A)
        #expect(result.color(20, 10) == 0xFFFFFF && result.color(150, 40) == 0xFFFFFF)
        // The same mark on an image that begins elsewhere on the desktop.
        #expect(try flattened(box, origin: CGPoint(x: 30, y: 10)).color(20, 20) == 0xFF453A)
    }

    @Test func highlightsKeepTheTextReadable() throws {
        let line = document(.highlighter, from: CGPoint(x: 20, y: 100), to: CGPoint(x: 160, y: 100))
        let result = try flattened(line)
        #expect(result.color(60, 100) == 0x000000 || result.color(61.5, 100) == 0x000000)
        #expect(result.color(60, 100) == 0xFFE066 || result.color(61.5, 100) == 0xFFE066)
    }

    @Test(arguments: [MarkRedaction.pixelate, .blur, .solid]) func redactionsLeaveNothingBehind(mode: MarkRedaction) throws {
        let result = try flattened(document(.redaction, from: CGPoint(x: 20, y: 90), to: CGPoint(x: 120, y: 130)) {
            $0.redaction = mode
            $0.strength = 0
        })
        // The stripes are three pixels wide. Nothing as sharp as that may be left.
        var changes = 0
        for x in 60..<220 where result.color(x: x, y: 220)! != result.color(x: x + 1, y: 220)! { changes += 1 }
        let contrast = (60..<220).map { Int(result.color(x: $0, y: 220)!.green) }
        #expect(changes < 60 && contrast.max()! - contrast.min()! < 120)
        #expect(result.color(0, 80) == 0x000000)
    }

    @Test func aLensAboveARedactionShowsTheRedaction() throws {
        let document = document(.redaction, from: CGPoint(x: 20, y: 90), to: CGPoint(x: 160, y: 140)) { $0.redaction = .solid; $0.color = 0x00FF00 }
        document.begin(tool: .magnifier, style: markStyle(tool: .magnifier), at: MarkPoint(CGPoint(x: 90, y: 115)))
        document.drag(to: MarkPoint(CGPoint(x: 110, y: 115)), modifiers: MarkModifiers(proportional: false, fromCenter: false))
        #expect(document.finish() != nil)
        let result = try flattened(document)
        #expect(result.color(90, 115) == 0x00FF00)
        // The ring around it is white.
        #expect((105..<115).contains { result.color(CGFloat($0), 115) == 0xFFFFFF })
    }

    @Test func spotlightsDarkenTheRest() throws {
        let result = try flattened(document(.spotlight, from: CGPoint(x: 40, y: 20), to: CGPoint(x: 100, y: 60)))
        #expect(result.color(70, 40) == 0xFFFFFF)
        #expect(result.color(150, 40) & 0xFF < 0xA0)
    }

    @Test func textIsDrawn() throws {
        let document = MarkDocument()
        document.begin(tool: .text, style: markStyle(tool: .text), at: MarkPoint(CGPoint(x: 60, y: 40)))
        let id = try #require(document.finish())
        let size = TextDrawing.measure("Hello", size: 20)
        document.setText(id: id, text: "Hello", width: size.width, height: size.height)
        let result = try flattened(document)
        let inked = (0..<400).filter { x in (40..<120).contains { result.color(x: x, y: $0)! != (255, 255, 255) } }
        #expect(inked.count > 60)
        #expect(document.text(id: id) == "Hello")
    }

    @Test func measuresEveryLine() {
        let one = TextDrawing.measure("Hello", size: 20), two = TextDrawing.measure("Hello\n", size: 20)
        #expect(two.height > one.height * 1.8 && one.width > 40)
        #expect(TextDrawing.measure("", size: 20).height == one.height)
    }
}
