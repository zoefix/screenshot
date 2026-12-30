import AppKit
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Canvas

func keyPress(_ code: Int, _ characters: String = "", _ flags: NSEvent.ModifierFlags = []) throws -> NSEvent {
    try #require(NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: characters,
        charactersIgnoringModifiers: characters, isARepeat: false, keyCode: UInt16(code)))
}

/// Everything about marks that needs no mouse.
@Suite struct MarkKeyboardTests {
    private static let room = CGRect(x: 0, y: 0, width: 200, height: 150)
    private let store = TemporaryPreferences()

    private func controller() -> MarkController {
        let controller = MarkController(styles: MarkStyles(store.preferences))
        controller.room = { Self.room }
        return controller
    }

    @Test func keysMeanWhatTheySay() throws {
        func meaning(_ code: Int, _ characters: String = "", _ flags: NSEvent.ModifierFlags = []) throws -> MarkController.Command? {
            MarkController.Command(try keyPress(code, characters, flags), step: 0.5)
        }
        #expect(try meaning(123) == .move(dx: -0.5, dy: 0) && meaning(125, "", .shift) == .move(dx: 0, dy: 5))
        #expect(try meaning(124, "", .command) == .resize(dx: 0.5, dy: 0) && meaning(126, "", [.command, .shift]) == .resize(dx: 0, dy: -5))
        #expect(try meaning(48, "\t") == .walk(1) && meaning(48, "\t", .shift) == .walk(-1) && meaning(48, "\t", .control) == nil)
        #expect(try meaning(49, " ") == .place && meaning(49, " ", .command) == nil)
    }

    @Test(arguments: MarkTool.toolbar + MarkTool.extra) func everyToolWorksWithoutAMouse(tool: MarkTool) throws {
        let controller = controller()
        var typed: [UInt64] = []
        controller.onType = { typed.append($0) }
        #expect(!controller.perform(.place), "there is no tool")
        controller.choose(tool)
        #expect(controller.perform(.place))
        if let text = typed.first { controller.finishTyping("Hi", in: text) }
        #expect((typed.count == 1) == (tool == .text))
        let mark = try #require(controller.marks.first), selected = try #require(controller.document.selection())
        #expect(controller.marks.count == 1 && mark.tool == tool && selected.id == mark.id)
        #expect(Self.room.contains(CGPoint(x: mark.area.midX, y: mark.area.midY)))
        // The arrows go on with it.
        #expect(controller.perform(.move(dx: 10, dy: 5)))
        let moved = try #require(controller.marks.first).area
        #expect(abs(moved.midX - mark.area.midX - 10) < 0.1 && abs(moved.midY - mark.area.midY - 5) < 0.1)
        #expect(controller.perform(.delete) && controller.document.isEmpty())
    }

    @Test func withoutAPlaceNothingIsPutDown() {
        let controller = MarkController(styles: MarkStyles(store.preferences))
        controller.choose(.rectangle)
        #expect(!controller.perform(.place) && controller.document.isEmpty())
    }

    @Test func oneDoesNotHideTheOther() {
        let controller = controller()
        controller.choose(.rectangle)
        for _ in 0..<3 { #expect(controller.perform(.place)) }
        #expect(Set(controller.marks.map(\.area.midX)).count == 3)
    }

    @Test func commandAndTheArrowsMakeItLarger() throws {
        let controller = controller()
        #expect(!controller.perform(.resize(dx: 1, dy: 1)), "nothing is selected")
        for tool in [MarkTool.rectangle, .arrow, .magnifier] {
            controller.choose(tool)
            #expect(controller.perform(.place))
            let before = try #require(controller.marks.last).area
            #expect(controller.perform(.resize(dx: 20, dy: 0)))
            let after = try #require(controller.marks.last).area
            #expect(after.width > before.width && after.minX <= before.minX, "\(tool)")
            #expect(controller.perform(.undo))
            #expect(controller.marks.last?.area == before, "one step for each key")
        }
    }

    @Test func tabGoesFromTheOldestToTheNewest() {
        let controller = controller()
        // Nothing is painted for a spotlight, but it is a mark like all others.
        for tool in [MarkTool.rectangle, .spotlight, .counter] {
            controller.choose(tool)
            #expect(controller.perform(.place))
        }
        controller.select(nil)
        let ids = controller.marks.map(\.id)
        #expect(ids.count == 3)
        for id in ids { #expect(controller.perform(.walk(1)) && controller.document.selection()?.id == id) }
        #expect(!controller.perform(.walk(1)) && controller.document.selection()?.id == ids[2], "somebody else goes on from here")
        #expect(controller.perform(.walk(-1)) && controller.document.selection()?.id == ids[1])
        controller.select(nil)
        #expect(controller.perform(.walk(-1)) && controller.document.selection()?.id == ids[2])
    }

    @Test func marksSayWhatTheyAre() throws {
        let controller = controller()
        var typed: UInt64?
        controller.onType = { typed = $0 }
        controller.choose(.counter)
        #expect(controller.perform(.place))
        controller.choose(.text)
        #expect(controller.perform(.place))
        controller.finishTyping("Look here", in: try #require(typed))
        #expect(controller.marks.map(\.name) == ["marks.tool.counter 1", "marks.tool.text Look here"])
    }

    @Test func everythingIsSaidOnce() {
        let controller = controller(), ear = Ear()
        ear.listen {
            controller.choose(.rectangle)
            #expect(ear.empty() == ["marks.tool.rectangle"])
            _ = controller.perform(.place)
            #expect(ear.empty() == ["access.mark.placed"])
            _ = controller.perform(.move(dx: 1, dy: 0))
            #expect(ear.empty().isEmpty, "VoiceOver has keys of its own for places")
            controller.select(nil)
            _ = controller.perform(.walk(1))
            #expect(ear.empty() == ["marks.tool.rectangle"])
            _ = controller.perform(.delete)
            _ = controller.perform(.undo)
            #expect(ear.empty() == ["access.mark.deleted", "action.undo"])
            controller.choose(.rectangle)
            controller.choose(nil)
            #expect(ear.empty() == ["access.tool.none"], "it was put away the first time")
        }
    }
}

@Suite struct MarkElementsTests {
    private let store = TemporaryPreferences()

    @Test func voiceOverFindsEveryMark() throws {
        let controller = MarkController(styles: MarkStyles(store.preferences)), view = NSView(frame: CGRect(x: 0, y: 0, width: 400, height: 300))
        let host = MarkHost(view: view, controller: controller) { _, _ in }
        host.show(nil, area: CGRect(x: 0, y: 0, width: 200, height: 150), in: view.bounds)
        let list = try #require(view.subviews.compactMap { $0 as? MarkElements }.first)
        #expect(!list.isAccessibilityElement(), "there is nothing to be found yet")
        for tool in [MarkTool.rectangle, .spotlight] {
            controller.choose(tool)
            #expect(controller.perform(.place))
        }
        let found = try #require(list.accessibilityChildren() as? [DrawnElement])
        #expect(list.isAccessibilityElement() && found.map { $0.accessibilityLabel() } == ["marks.tool.rectangle", "marks.tool.spotlight"])
        #expect(found.map { $0.isAccessibilitySelected() } == [false, true])
        #expect(found[0].accessibilityPerformPress() && controller.document.selection()?.id == controller.marks[0].id)
        // The same ones, or VoiceOver would lose its place.
        let again = try #require(list.accessibilityChildren() as? [DrawnElement])
        #expect(again[0] === found[0] && again[1] === found[1])
        let actions = try #require(found[0].accessibilityCustomActions())
        #expect(actions.map(\.name) == ["history.delete"] && actions[0].handler?() == true && controller.marks.count == 1)
        host.release()
        #expect(view.subviews.isEmpty)
    }
}
