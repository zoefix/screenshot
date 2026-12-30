import AppKit
import ScreenshotCore
import ScreenshotKit

/// Turns what the user does into changes of the marks. Knows nothing about views; all points are those of the document.
public final class MarkController {
    public enum Command: Equatable {
        case undo, redo, delete, duplicate, deselect
        case move(dx: Double, dy: Double)
        case resize(dx: Double, dy: Double)
        /// To the next mark or to the one before. Nothing happens behind the last one.
        case walk(Int)
        /// Puts down a mark of the chosen tool, or opens the text that is selected.
        case place
    }

    public let document: MarkDocument
    public private(set) var tool: MarkTool?

    /// Marks, selection, tool or style changed.
    public var onChange: (() -> Void)?
    /// The user wants to type the text of a mark.
    public var onType: ((UInt64) -> Void)?
    /// What has been typed so far has to get into the document, because something else is about to change it.
    public var onInterrupt: (() -> Void)?
    /// Finds the line of text at a point, so that the highlighter can follow it.
    public var textLine: ((CGPoint) -> CGRect?)?
    /// How near a mark or a handle the pointer has to be, in points of the document.
    public var reach: Double = 9
    /// The part of the document that can be seen. What is put down with the keyboard goes into the middle of it.
    var room: () -> CGRect = { .zero }

    private struct Press {
        let start: CGPoint
        /// What was under the pointer, which a click means when nothing has been drawn.
        var hit: MarkHit?
        var isCreating = false
        var wasSelected = false
        var followsText = false
        var hasMoved = false
    }

    let styles: MarkStyles
    /// The mark whose text is being typed.
    private var typing: UInt64?
    private var press: Press?

    public init(document: MarkDocument = MarkDocument(), styles: MarkStyles) {
        self.document = document
        self.styles = styles
    }

    public var isPressed: Bool { press != nil }
    public var canUndo: Bool { document.canUndo() }
    public var canRedo: Bool { document.canRedo() }

    // MARK: Tools and styles

    /// Choosing the same tool again puts it away.
    public func choose(_ new: MarkTool?) {
        let before = tool
        tool = new == before ? nil : new
        document.select(id: nil)
        changed()
        if tool != before { Announcement.say(tool?.name ?? L("access.tool.none")) }
    }

    /// The tool whose options are on offer: that of the selected mark, or the chosen one.
    public var styledTool: MarkTool? { document.selection()?.tool ?? tool }

    public var style: MarkStyle? { document.selection()?.style ?? tool.map { styles[$0] } }

    public var options: [MarkOption] {
        guard let styledTool, let style else { return [] }
        return MarkOption.options(for: styledTool, style)
    }

    public func apply(_ option: MarkOption, _ choice: String) {
        guard let style else { return }
        restyle(option.style(style, choosing: choice))
        if let name = option.choices.first(where: { $0.id == choice })?.name { Announcement.say(name) }
    }

    public func apply(color: UInt32) {
        guard var style else { return }
        style.color = color
        restyle(style)
    }

    private func restyle(_ style: MarkStyle) {
        guard let styledTool else { return }
        styles[styledTool] = style
        if let selection = document.selection() {
            document.restyle(style: style)
            // While a text is being typed, only its editor knows what it says. It measures again when it hears of the change.
            if selection.tool == .text, selection.id != typing { measure(selection.id) }
        }
        changed()
    }

    /// Covers places somebody else has found, in the way the user covers things.
    public func cover(_ places: [CGRect]) {
        guard press == nil, !places.isEmpty else { return }
        document.cover(places: places.map { MarkArea($0) }, style: styles[.redaction])
        changed()
    }

    // MARK: Pointer

    /// Returns false when the press has nothing to do with marks.
    public func pointerDown(at point: CGPoint, clicks: Int = 1) -> Bool {
        let hit = document.hit(at: MarkPoint(point), reach: reach), selected = document.selection()
        if clicks == 2, let hit, tool(of: hit.id) == .text {
            type(hit.id)
            return true
        }
        if let hit, isGrabbed(hit, selected) {
            document.select(id: hit.id)
            document.grab(part: hit.part, at: MarkPoint(point))
            press = Press(start: point, hit: hit, wasSelected: hit.id == selected?.id)
            changed()
            return true
        }
        guard let tool else {
            guard selected != nil else { return false }
            document.select(id: nil)
            changed()
            return true
        }
        begin(tool, at: point, over: hit)
        return true
    }

    public func pointerDragged(to point: CGPoint, proportional: Bool, fromCenter: Bool) {
        guard var press else { return }
        if hypot(point.x - press.start.x, point.y - press.start.y) >= 2 { press.hasMoved = true }
        self.press = press
        guard press.hasMoved else { return }
        document.drag(
            to: MarkPoint(point), modifiers: MarkModifiers(proportional: proportional || press.followsText, fromCenter: fromCenter))
        changed()
    }

    public func pointerUp() {
        guard let press else { return }
        self.press = nil
        let created = document.finish()
        if press.isCreating {
            if created == nil { document.select(id: press.hit?.id) }
            if let created, tool == .text { return type(created) }
        } else if !press.hasMoved, press.wasSelected, let id = press.hit?.id, press.hit?.part == .body, tool(of: id) == .text {
            return type(id)
        } else if press.hasMoved, let id = press.hit?.id, tool(of: id) == .text {
            measure(id)
        }
        changed()
    }

    public func cancelPress() {
        guard press != nil else { return }
        press = nil
        document.cancel()
        changed()
    }

    public func cursor(at point: CGPoint) -> NSCursor? {
        if let hit = press?.hit ?? document.hit(at: MarkPoint(point), reach: reach) {
            let selection = document.selection()
            if case .handle(let index) = hit.part, let handle = selection?.handles.first(where: { $0.index == index }) {
                return handle.direction.cursor
            }
            if press?.isCreating != true, isGrabbed(hit, selection) { return press == nil ? .openHand : .closedHand }
        }
        guard let tool else { return nil }
        return tool == .text ? .iBeam : .crosshair
    }

    private func begin(_ tool: MarkTool, at point: CGPoint, over hit: MarkHit?) {
        var style = styles[tool], start = point, followsText = false
        if tool == .highlighter, let line = textLine?(point) {
            style.size = line.height + 4
            start.y = line.midY
            followsText = true
        }
        document.begin(tool: tool, style: style, at: MarkPoint(start))
        press = Press(start: point, hit: hit, isCreating: true, followsText: followsText)
        changed()
    }

    /// Handles always; bodies of what is selected; of anything while no tool is chosen; and of its own kind for a tool that
    /// works with clicks, which would otherwise put a second one on top.
    private func isGrabbed(_ hit: MarkHit, _ selected: MarkSelection?) -> Bool {
        if case .handle = hit.part { return true }
        if hit.id == selected?.id { return true }
        guard let tool else { return true }
        return tool.isPlacedByClick && self.tool(of: hit.id) == tool
    }

    /// The document tells it only about the selected mark.
    private func tool(of id: UInt64) -> MarkTool? {
        let selected = document.selection()
        if selected?.id == id { return selected?.tool }
        document.select(id: id)
        defer { document.select(id: selected?.id) }
        return document.selection()?.tool
    }

    // MARK: Text

    func type(_ id: UInt64) {
        press = nil
        typing = id
        document.select(id: id)
        changed()
        onType?(id)
    }

    /// Makes room for what has been typed so far.
    func typed(_ text: String, in id: UInt64) {
        guard let style = document.selection()?.style else { return }
        let size = TextDrawing.measure(text, size: style.size)
        document.measure(id: id, width: size.width, height: size.height)
        changed()
    }

    func finishTyping(_ text: String, in id: UInt64) {
        typing = nil
        let clean = text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "" : text
        let size = TextDrawing.measure(clean, size: document.selection()?.style.size ?? 20)
        document.setText(id: id, text: clean, width: size.width, height: size.height)
        changed()
    }

    func measure(_ id: UInt64) {
        guard let text = document.text(id: id), let style = document.selection()?.style else { return }
        let size = TextDrawing.measure(text, size: style.size)
        document.measure(id: id, width: size.width, height: size.height)
    }

    // MARK: Commands

    /// Returns false when there was nothing to do.
    public func perform(_ command: Command) -> Bool {
        guard press == nil else { return false }
        interruptTyping()
        let selection = document.selection()
        switch command {
        case .undo:
            guard document.undo() else { return false }
            Announcement.say(L("action.undo"))
        case .redo:
            guard document.redo() else { return false }
            Announcement.say(L("studio.menu.redo"))
        case .delete:
            guard let selection else { return false }
            say("access.mark.deleted", selection.id)
            document.delete(id: selection.id)
        case .duplicate:
            guard let selection else { return false }
            if let copy = document.duplicate(id: selection.id) { say("access.mark.placed", copy) }
        case .deselect:
            guard selection != nil || tool != nil else { return false }
            if selection != nil { document.select(id: nil) } else { tool = nil }
        case .move(let dx, let dy):
            guard selection != nil else { return false }
            document.nudge(dx: dx, dy: dy)
        case .resize(let dx, let dy):
            guard let selection else { return false }
            pull(selection, dx: dx, dy: dy)
        case .walk(let step): return walk(step, from: selection?.id)
        case .place: return place(over: selection)
        }
        changed()
        return true
    }

    func interruptTyping() { if typing != nil { onInterrupt?() } }

    func changed() { onChange?() }
}

extension MarkController.Command {
    /// What a key means while marks are drawn, or nil. `step` is the distance an arrow key moves a mark.
    public init?(_ event: NSEvent, step: Double) {
        let command = event.modifierFlags.contains(.command), shift = event.modifierFlags.contains(.shift)
        let isPlain = event.modifierFlags.isDisjoint(with: [.command, .control, .option]), distance = shift ? step * 10 : step
        func go(_ dx: Double, _ dy: Double) -> MarkController.Command {
            command ? .resize(dx: dx * distance, dy: dy * distance) : .move(dx: dx * distance, dy: dy * distance)
        }
        switch (event.keyCode, event.charactersIgnoringModifiers?.lowercased()) {
        case (_, "z") where command: self = shift ? .redo : .undo
        case (_, "d") where command: self = .duplicate
        case (51, _), (117, _): self = .delete
        case (123, _): self = go(-1, 0)
        case (124, _): self = go(1, 0)
        case (125, _): self = go(0, 1)
        case (126, _): self = go(0, -1)
        case (48, _) where isPlain: self = .walk(shift ? -1 : 1)
        case (49, _) where isPlain && !event.isARepeat: self = .place
        default: return nil
        }
    }
}

private extension MarkDirection {
    var cursor: NSCursor {
        let position: NSCursor.FrameResizePosition? = switch self {
        case .topLeft: .topLeft
        case .top: .top
        case .topRight: .topRight
        case .right: .right
        case .bottomRight: .bottomRight
        case .bottom: .bottom
        case .bottomLeft: .bottomLeft
        case .left: .left
        case .any: nil
        }
        return position.map { .frameResize(position: $0, directions: .all) } ?? .openHand
    }
}
