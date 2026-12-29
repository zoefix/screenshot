import CoreGraphics
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Canvas

@Suite struct MarkControllerTests {
    private let store = TemporaryPreferences()
    private func controller() -> MarkController { MarkController(styles: MarkStyles(store.preferences)) }

    @Test func drawsWithTheChosenTool() {
        let controller = controller()
        #expect(!controller.pointerDown(at: CGPoint(x: 10, y: 10)))
        controller.choose(.arrow)
        controller.draw(from: CGPoint(x: 10, y: 10), to: CGPoint(x: 90, y: 60))
        #expect(controller.document.selection()?.tool == .arrow)
        #expect(controller.document.marks().count == 1)
        #expect(controller.canUndo && controller.perform(.undo) && controller.document.isEmpty())
        #expect(controller.perform(.redo) && !controller.document.isEmpty())
    }

    @Test func choosingAToolTwicePutsItAway() {
        let controller = controller()
        controller.choose(.pen)
        controller.choose(.pen)
        #expect(controller.tool == nil)
    }

    @Test func aClickSelectsWhatWasDrawnBefore() {
        let controller = controller()
        controller.choose(.rectangle)
        controller.draw(from: CGPoint(x: 10, y: 10), to: CGPoint(x: 90, y: 60))
        controller.draw(from: CGPoint(x: 110, y: 10), to: CGPoint(x: 190, y: 60))
        let second = controller.document.selection()?.id
        controller.click(CGPoint(x: 10, y: 35))
        #expect(controller.document.selection() != nil && controller.document.selection()?.id != second)
        #expect(controller.document.marks().count == 2)
    }

    @Test func aSelectedMarkMoves() throws {
        let controller = controller()
        controller.choose(.rectangle)
        controller.draw(from: CGPoint(x: 10, y: 10), to: CGPoint(x: 90, y: 60))
        // On its line, but not on a handle.
        controller.draw(from: CGPoint(x: 30, y: 10), to: CGPoint(x: 50, y: 40))
        let area = try #require(controller.document.selection()?.area)
        #expect(controller.document.marks().count == 1 && area.x == 30 && area.y == 40)
    }

    @Test func aClickWithTheTextToolOpensTheEditor() {
        let controller = controller()
        var typed: [UInt64] = []
        controller.onType = { typed.append($0) }
        controller.choose(.text)
        controller.click(CGPoint(x: 50, y: 50))
        #expect(typed.count == 1)
        controller.finishTyping("Hi", in: typed[0])
        // On the text itself it means the same text, elsewhere a new one.
        controller.click(CGPoint(x: 55, y: 50))
        #expect(controller.document.marks().count == 1 && typed.last == typed.first)
        controller.finishTyping("Hi there", in: typed[0])
        controller.click(CGPoint(x: 50, y: 120))
        #expect(typed.last != typed.first)
        controller.finishTyping("  ", in: typed.last!)
        #expect(controller.document.marks().count == 1)
    }

    @Test func theHighlighterFollowsALineOfText() throws {
        let controller = controller()
        controller.textLine = { _ in CGRect(x: 10, y: 40, width: 150, height: 16) }
        controller.choose(.highlighter)
        controller.draw(from: CGPoint(x: 20, y: 44), to: CGPoint(x: 120, y: 53))
        let area = try #require(controller.document.marks().first?.area.rect)
        #expect(abs(area.midY - 48) < 0.6 && (18...24).contains(area.height))
    }

    @Test func stylesAreRememberedForEachTool() throws {
        let controller = controller()
        controller.choose(.arrow)
        let color = try #require(controller.options.first { $0.id == "color" })
        controller.apply(color, "blue")
        controller.choose(.rectangle)
        #expect(controller.style?.color == 0xFF453A)
        let next = self.controller()
        next.choose(.arrow)
        #expect(next.style?.color == 0x0A84FF)
    }

    @Test func aStyleChangesTheSelectedMark() throws {
        let controller = controller()
        controller.choose(.rectangle)
        controller.draw(from: CGPoint(x: 10, y: 10), to: CGPoint(x: 90, y: 60))
        let fill = try #require(controller.options.first { $0.id == "fill" })
        controller.apply(fill, "solid")
        #expect(controller.document.selection()?.style.fill == .solid)
        #expect(controller.perform(.undo) && controller.document.marks().count == 1)
        #expect(controller.document.selection()?.style.fill != .solid || controller.document.selection() == nil)
    }

    @Test(arguments: MarkTool.toolbar + MarkTool.extra) func everyToolHasADigitAndOptions(tool: MarkTool) throws {
        if let digit = tool.digit { #expect(MarkTool(digit: digit) == tool) } else { #expect(MarkTool.extra.contains(tool)) }
        let options = MarkOption.options(for: tool, markStyle(tool: tool))
        #expect(!options.isEmpty)
        for option in options {
            #expect(Set(option.choices.map(\.id)).count == option.choices.count)
            for choice in option.choices {
                let style = option.style(markStyle(tool: tool), choosing: choice.id)
                #expect(option.chosen(in: style) == choice.id, "\(option.id) \(choice.id)")
            }
        }
    }

    @Test func hostilePreferencesAreHarmless() {
        store.preferences[PreferenceKey("marks.styles", "")] = #"{"pen":{"width":1e300,"zoom":-5,"line":"nonsense","stamp":"💣"}}"#
        let style = MarkStyles(store.preferences)[.pen]
        #expect(style.width == 40 && style.zoom == 1 && style.line == markStyle(tool: .pen).line && style.stamp != "💣")
    }
}
