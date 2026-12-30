import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// The tools for drawing during a recording: a few of those for screenshots, five colors, and nothing to adjust.
/// Next to the controls of the recording and like them never part of the movie.
final class DrawingStrip: NSPanel {
    private weak var board: DrawingBoard?
    private let caption = RecordCaption()
    private var tools: [(tool: MarkTool, button: BarButton)] = []
    private var colors: [(color: UInt32, button: BarButton)] = []
    private var takeBack: BarButton?
    private var clear: BarButton?
    private var fading: BarButton?

    init(_ board: DrawingBoard) {
        self.board = board
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = RecordLevel.controls
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        appearance = NSAppearance(named: .darkAqua)
        build()
        refresh()
    }

    /// The keyboard belongs to what is drawn on.
    override var canBecomeKey: Bool { false }

    private func build() {
        tools = DrawingBoard.tools.enumerated().map { index, tool in
            (tool, button(.symbol(tool.symbol), tool.name, key: String(index + 1), .choice) { $0.choose(tool) })
        }
        colors = DrawingBoard.colors.enumerated().map { index, color in
            let key = String(tools.count + index + 1)
            return (color.value, button(.color(NSColor(mark: color.value)), L("marks.color.\(color.key)"), key: key, .choice) {
                $0.choose(color: color.value)
            })
        }
        let takeBack = button(.symbol("arrow.uturn.backward"), L("action.undo"), key: "⌘Z") { $0.takeBack() }
        let clear = button(.symbol("eraser"), L("record.draw.clear"), key: "⌫") { $0.clear() }
        let fading = button(.symbol("timer"), L("record.draw.fades"), key: "F", .toggle) { $0.toggleFading() }
        let end = button(.symbol("xmark"), L("record.draw.end"), key: "esc") { $0.stop() }
        (self.takeBack, self.clear, self.fading) = (takeBack, clear, fading)
        let groups: [[NSView]] = [tools.map { $0.button }, colors.map { $0.button }, [takeBack, clear, fading], [end]]
        var views: [NSView] = []
        for group in groups {
            if !views.isEmpty { views.append(Hairline()) }
            views += group
        }
        let row = NSStackView(views: views)
        row.spacing = 2
        let glass = GlassView(row, insets: NSEdgeInsets(top: 4, left: 4, bottom: 4, right: 4), cornerRadius: BarButton.barHeight / 2, isDark: true)
        let column = NSStackView(views: [glass, caption])
        column.orientation = .vertical
        column.spacing = RecordCaption.gap
        column.edgeInsets = RecordCaption.insets
        column.setAccessibilityRole(.toolbar)
        column.setAccessibilityLabel(L("keys.tools"))
        contentView = column
    }

    private func button(
        _ face: BarButton.Face, _ name: String, key: String, _ kind: GlassButton.Kind = .action, _ perform: @escaping (DrawingBoard) -> Void
    ) -> BarButton {
        let button = BarButton(face, label: name, key: key, kind: kind) { [weak self] in if let board = self?.board { perform(board) } }
        button.onFocusChange = { [weak self] in self?.caption.show($0 ? name : nil, key: key) }
        return button
    }

    func refresh() {
        guard let board else { return }
        for (tool, button) in tools { button.isChosen = tool == board.tool }
        for (color, button) in colors { button.isChosen = color == board.color }
        takeBack?.isEnabled = board.canTakeBack
        clear?.isEnabled = !board.document.isEmpty()
        fading?.isChosen = board.fades
    }

    /// Below the controls of the recording, and with them wherever they go. Above them where there is no room.
    func appear(beside controls: NSWindow?, on area: CGRect) {
        guard let contentView, let screen = controls?.screen ?? Desktop.screen(at: CGPoint(x: area.midX, y: area.midY)) else { return }
        let size = contentView.fittingSize, visible = screen.visibleFrame
        var origin = CGPoint(x: visible.midX - size.width / 2, y: visible.minY + 32)
        if let controls {
            // Both windows have room for a line below their buttons, and most of it is empty.
            let overlap = RecordCaption.insets.bottom, below = controls.frame.minY - size.height + overlap
            origin = CGPoint(x: controls.frame.midX - size.width / 2, y: below >= visible.minY ? below : controls.frame.maxY - overlap)
        }
        origin.x = origin.x.clamped(visible.minX, visible.maxX - size.width).rounded()
        setFrame(CGRect(origin: origin, size: size), display: true)
        alphaValue = 0
        orderFrontRegardless()
        controls?.addChildWindow(self, ordered: .above)
        NSAnimationContext.runAnimationGroup { $0.duration = 0.16; animator().alphaValue = 1 }
    }

    func disappear() {
        parent?.removeChildWindow(self)
        orderOut(nil)
        contentView = nil
        close()
    }
}
