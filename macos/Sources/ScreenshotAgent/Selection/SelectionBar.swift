import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// The tools next to a finished selection: marks to draw on it, and what to do with it.
final class SelectionBar: NSView {
    enum Action: CaseIterable { case read, translate, pin, scroll, record, edit, save, cancel, copy, undo, pickColor }

    var onAction: ((Action) -> Void)?
    var onTool: ((MarkTool) -> Void)?
    /// Name and key of the button under the pointer, or nil.
    var onDescribe: (((key: String, label: String)?) -> Void)?

    private var tools: [(tool: MarkTool, button: BarButton)] = []
    private lazy var colorButton = button(.color, .pickColor)
    private lazy var undoButton = button(.symbol("arrow.uturn.backward"), .undo)
    /// All of them, from left to right.
    private(set) var buttons: [GlassButton] = []
    private let container = NSGlassEffectContainerView()

    /// `actions` are those on offer besides copying.
    init(actions: [Action]) {
        super.init(frame: .zero)
        tools = (MarkTool.toolbar + MarkTool.extra).map { tool in
            let key = tool.digit ?? ""
            let button = BarButton(.symbol(tool.symbol), label: tool.name, key: key, kind: .choice) { [weak self] in self?.onTool?(tool) }
            describe(button, key: key, tool.name)
            return (tool, button)
        }
        let copy = ProminentButton(
            symbol: "checkmark", title: L("action.copy"), key: Action.copy.key, target: self, action: #selector(copySelection))
        copy.onFocusChange = { [weak self] in self?.onDescribe?($0 ? (Action.copy.key, Action.copy.name) : nil) }

        let ways = actions.map { button(.symbol($0.symbol), $0) }
        let round = tools.map(\.button) + [colorButton, undoButton] + ways
        buttons = round
        buttons.append(copy)
        let marks = group(tools.map(\.button) + [Hairline(), colorButton, undoButton]), others = group(ways)
        let row = NSStackView(views: [marks, others, copy])
        row.spacing = 8
        container.spacing = 8
        container.contentView = row
        container.translatesAutoresizingMaskIntoConstraints = false
        addSubview(container)
        NSLayoutConstraint.activate([
            container.topAnchor.constraint(equalTo: topAnchor), container.bottomAnchor.constraint(equalTo: bottomAnchor),
            container.leadingAnchor.constraint(equalTo: leadingAnchor), container.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityRole(.toolbar)
        setAccessibilityLabel(L("selection.toolbar"))
        show(nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    func show(_ controller: MarkController?, isPickingColor: Bool = false) {
        for (tool, button) in tools { button.isChosen = controller?.tool == tool }
        colorButton.show(.color(NSColor(mark: controller?.style?.color ?? MarkOption.colors[0].value)))
        colorButton.isEnabled = controller?.style != nil
        colorButton.isChosen = isPickingColor
        undoButton.isEnabled = controller?.canUndo == true
    }

    private enum Face { case color, symbol(String) }

    private func button(_ face: Face, _ action: Action) -> BarButton {
        let picture: BarButton.Face = switch face {
        case .color: .color(.white)
        case .symbol(let name): .symbol(name)
        }
        let kind: GlassButton.Kind = action == .pickColor ? .toggle : .action
        let button = BarButton(picture, label: action.name, key: action.key, kind: kind) { [weak self] in self?.onAction?(action) }
        describe(button, key: action.key, action.name)
        return button
    }

    private func group(_ views: [NSView]) -> NSView {
        let row = NSStackView(views: views)
        row.spacing = 2
        return GlassView(row, insets: NSEdgeInsets(top: 4, left: 4, bottom: 4, right: 4), cornerRadius: BarButton.barHeight / 2, isDark: true)
    }

    private func describe(_ button: GlassButton, key: String, _ label: String) {
        button.onFocusChange = { [weak self] in self?.onDescribe?($0 ? (key, label) : nil) }
    }

    @objc private func copySelection() { onAction?(.copy) }
}

extension SelectionBar.Action {
    var symbol: String {
        switch self {
        case .read: "text.viewfinder"
        case .translate: "translate"
        case .pin: "pin"
        case .scroll: "arrow.up.and.down.square"
        case .record: "record.circle"
        case .edit: "macwindow.and.cursorarrow"
        case .save: "square.and.arrow.down"
        case .cancel: "xmark"
        case .copy: "checkmark"
        case .undo: "arrow.uturn.backward"
        case .pickColor: "eyedropper"
        }
    }

    var key: String {
        switch self {
        case .read: "O"
        case .translate: "T"
        case .pin: "P"
        case .scroll: "L"
        case .record: "R"
        case .edit: "E"
        case .save: "S"
        case .cancel: "esc"
        case .copy: "↩"
        case .undo: "⌘Z"
        case .pickColor: "I"
        }
    }

    /// The letter that does it once an area is selected, if a letter does.
    init?(letter: String) {
        guard let action = Self.allCases.first(where: { $0.key.count == 1 && $0.key.lowercased() == letter }), action != .copy else { return nil }
        self = action
    }

    var name: String {
        switch self {
        case .read: L("selection.read")
        case .translate: L("selection.translate")
        case .pin: L("selection.pin")
        case .scroll: L("selection.scroll")
        case .record: L("selection.record")
        case .edit: L("selection.edit")
        case .save: L("action.save")
        case .cancel: L("action.cancel")
        case .copy: L("action.copy")
        case .undo: L("action.undo")
        case .pickColor: L("marks.pickColor")
        }
    }
}
