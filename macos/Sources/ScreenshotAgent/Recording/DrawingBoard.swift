import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// Drawing on the screen, before and while it is recorded. The window with the marks belongs into the movie, the tools do
/// not. That window is as large as what is recorded, so it exists only while somebody draws or there is something on it.
final class DrawingBoard {
    static let tools: [MarkTool] = [.pen, .highlighter, .arrow, .rectangle]
    static let colors: [(key: String, value: UInt32)] = MarkOption.colors.filter { ["red", "yellow", "green", "blue", "white"].contains($0.key) }
    /// The marker for screenshots darkens what is below it and has pale colors for that. This one only lies on top.
    private static let marker: UInt32 = 0xFFD60A
    /// After this time a mark goes away by itself, if the user wants that.
    static let patience = 3.0
    /// And it takes this long to go.
    private static let fadeOut = 0.35

    /// Drawing has begun or ended, or the window with the marks has come or gone.
    var onChange: (() -> Void)?
    /// The window next to which the tools appear. Without one they are in the lower part of the display.
    var anchor: () -> NSWindow? = { nil }

    private(set) var isDrawing = false
    let controller: MarkController
    private let area: CGRect
    private let preferences: Preferences
    private let patience: Double
    private let styles: MarkStyles
    private var panel: DrawingPanel?
    private var strip: DrawingStrip?
    private var farewells: [UInt64: Task<Void, Never>] = [:]
    /// Something has gone by itself. Taking back means the last thing that is still there from then on.
    private var hasFaded = false
    /// The keyboard has put a mark down or gone to one, and is not done with it.
    private var isArranging = false

    /// `area` is in desktop points. Checks have less patience.
    init(in area: CGRect, preferences: Preferences, patience: Double = DrawingBoard.patience) {
        self.area = area
        self.preferences = preferences
        self.patience = patience
        styles = MarkStyles(preferences, name: "record.drawingStyles")
        controller = MarkController(styles: styles)
        if !Self.colors.contains(where: { $0.value == styles[.highlighter].color }) { styles[.highlighter].color = Self.marker }
        controller.onChange = { [weak self] in self?.changed() }
    }

    var windowID: CGWindowID? { panel.map { CGWindowID($0.windowNumber) } }
    var document: MarkDocument { controller.document }
    var tool: MarkTool? { controller.tool }
    var color: UInt32 { styles[tool ?? .pen].color }
    var fades: Bool { preferences[Key.drawingFades] }
    var canTakeBack: Bool { hasFaded ? !document.isEmpty() : controller.canUndo }

    // MARK: Beginning and ending

    func toggle() { if isDrawing { stop() } else { start() } }

    func start() {
        guard !isDrawing else { return }
        isDrawing = true
        if tool == nil { choose(.pen) }
        let panel = panel ?? open()
        panel.isDrawing = true
        let strip = DrawingStrip(self)
        self.strip = strip
        strip.appear(beside: anchor(), on: area)
        onChange?()
    }

    /// The marks stay until somebody clears them, and clicks reach what is below them again.
    func stop() {
        guard isDrawing else { return }
        isDrawing = false
        controller.cancelPress()
        finished()
        strip?.disappear()
        strip = nil
        panel?.isDrawing = false
        closeIfEmpty()
        onChange?()
        Announcement.say(L("record.draw.end"))
    }

    func close() {
        isDrawing = false
        farewells.values.forEach { $0.cancel() }
        farewells = [:]
        strip?.disappear()
        strip = nil
        panel?.release()
        panel = nil
    }

    private func open() -> DrawingPanel {
        let new = DrawingPanel(on: area, controller: controller, fadeOut: Self.fadeOut)
        new.content.onStroke = { [weak self] in self?.finished() }
        new.content.onKey = { [weak self] in self?.keyPressed($0) ?? false }
        panel = new
        return new
    }

    private func closeIfEmpty() {
        guard !isDrawing, panel != nil, document.isEmpty() else { return }
        Task {
            // The last marks are still on their way out.
            try? await Task.sleep(for: .seconds(Self.fadeOut))
            guard !isDrawing, document.isEmpty(), let panel else { return }
            panel.release()
            self.panel = nil
            onChange?()
        }
    }

    // MARK: What the tools do

    func choose(_ tool: MarkTool) {
        // The controller would put the same tool away.
        if tool != self.tool { controller.choose(tool) }
    }

    /// Everything but the marker has the same color: during a recording nobody has the time to look after each tool.
    func choose(color: UInt32) {
        for other in Self.tools where (other == .highlighter) == (tool == .highlighter) { styles[other].color = color }
        if held != nil { controller.apply(color: color) }
        changed()
        if let key = Self.colors.first(where: { $0.value == color })?.key { Announcement.say(L("marks.color.\(key)")) }
    }

    func toggleFading() {
        preferences[Key.drawingFades] = !fades
        changed()
        Announcement.say(L(fades ? "access.on" : "access.off", L("record.draw.fades")))
    }

    // Any change would end a stroke that is still being drawn.

    func takeBack() {
        guard canTakeBack, !controller.isPressed else { return }
        if hasFaded, let last = document.marks().map(\.id).max() {
            document.delete(id: last)
            Announcement.say(L("action.undo"))
        } else {
            _ = controller.perform(.undo)
        }
        changed()
    }

    func clear() {
        guard !controller.isPressed else { return }
        document.clear()
        changed()
        Announcement.say(L("record.draw.clear"))
    }

    /// Returns false when the key means nothing here.
    func keyPressed(_ event: NSEvent) -> Bool {
        if let command = MarkController.Command(event, step: 1), arrange(command) { return true }
        let letter = event.charactersIgnoringModifiers?.lowercased() ?? ""
        if event.modifierFlags.contains(.command) {
            guard letter == "z" else { return false }
            takeBack()
            return true
        }
        switch (Int(event.keyCode), letter) {
        case (KeyCode.escape, _) where held != nil: finished()
        case (KeyCode.escape, _), (_, "d"): stop()
        case (51, _), (117, _): clear()
        case (_, "f"): toggleFading()
        default:
            // The digits are the tools and the colors in the order in which they are to be seen.
            guard let number = Int(letter), number > 0 else { return false }
            if number <= Self.tools.count { choose(Self.tools[number - 1]) } else {
                guard number <= Self.tools.count + Self.colors.count else { return false }
                choose(color: Self.colors[number - 1 - Self.tools.count].value)
            }
        }
        return true
    }

    /// What the keyboard does with a mark instead of the mouse: putting one down, going from one to the next, moving it and making it larger.
    /// Taking back is another matter here.
    private func arrange(_ command: MarkController.Command) -> Bool {
        switch command {
        case .undo, .redo, .deselect: return false
        case .walk:
            guard !document.isEmpty() else { return false }
            // Behind the last one it begins again.
            if controller.perform(command) { isArranging = true } else { finished() }
        default:
            guard controller.perform(command) else { return false }
            isArranging = document.selection() != nil
        }
        return true
    }

    // MARK: Marks

    private var held: UInt64? { isArranging ? document.selection()?.id : nil }

    private func finished() {
        isArranging = false
        document.select(id: nil)
        changed()
    }

    private func changed() {
        if !controller.isPressed { planFarewells() }
        panel?.content.refresh()
        strip?.refresh()
        closeIfEmpty()
    }

    /// Every mark has its own time to go, or none of them has.
    private func planFarewells() {
        let marks: Set<UInt64> = fades ? Set(document.marks().map(\.id)) : []
        for (id, farewell) in farewells where !marks.contains(id) {
            farewell.cancel()
            farewells[id] = nil
        }
        for id in marks where farewells[id] == nil {
            farewells[id] = Task {
                try? await Task.sleep(for: .seconds(patience))
                while !Task.isCancelled, controller.isPressed || held == id { try? await Task.sleep(for: .milliseconds(40)) }
                guard !Task.isCancelled else { return }
                hasFaded = true
                document.delete(id: id)
                changed()
            }
        }
    }
}
