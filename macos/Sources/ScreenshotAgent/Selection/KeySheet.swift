import AppKit
import ScreenshotKit

/// Every key of the selection at one glance, for as long as `?` is held down.
final class KeySheet: NSView {
    private typealias Line = (key: String, label: String)

    init() {
        super.init(frame: .zero)
        let choosing = Self.column(L("keys.choosing"), [
            ("⇥", L("keys.level")), ("⇧", L("keys.proportional")), ("⌥", L("keys.fromCenter")), ("␣", L("keys.move")),
            ("← ↑ ↓ →", L("keys.arrows")), ("C", L("keys.copyColor")), ("M", L("keys.ruler")), ("↩", L("keys.display")),
        ])
        let actions: [SelectionBar.Action] = [.copy, .save, .edit, .pin, .read, .translate, .scroll, .record]
        let selected = Self.column(L("keys.selected"), actions.map { ($0.key, $0.name) } + [
            ("F", L("action.style")), ("1 – 0", L("keys.tools")), ("I", L("marks.pickColor")), ("⌘Z", L("action.undo")),
            ("⌘ ← ↑ ↓ →", L("keys.resize")), ("⇧", L("keys.add")), ("esc", L("action.cancel")),
        ])
        let columns = NSStackView(views: [choosing, selected])
        columns.alignment = .top
        columns.spacing = 40
        let glass = GlassView(columns, insets: NSEdgeInsets(top: 22, left: 28, bottom: 24, right: 30), cornerRadius: 24, isDark: true)
        glass.translatesAutoresizingMaskIntoConstraints = false
        addSubview(glass)
        NSLayoutConstraint.activate([
            glass.topAnchor.constraint(equalTo: topAnchor), glass.bottomAnchor.constraint(equalTo: bottomAnchor),
            glass.leadingAnchor.constraint(equalTo: leadingAnchor), glass.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    private static func column(_ title: String, _ lines: [Line]) -> NSView {
        let heading = NSTextField.plain(size: 12, weight: .semibold, color: .white.withAlphaComponent(0.62))
        heading.stringValue = title
        let grid = NSGridView(views: lines.map { line in
            let label = NSTextField.plain(size: 12.5, color: .white.withAlphaComponent(0.94))
            label.stringValue = line.label
            return [KeyHints.cap(line.key), label]
        })
        grid.rowSpacing = 8
        grid.columnSpacing = 10
        grid.rowAlignment = .none
        grid.column(at: 0).xPlacement = .trailing
        for index in lines.indices { grid.row(at: index).yPlacement = .center }
        let column = NSStackView(views: [heading, grid])
        column.orientation = .vertical
        column.alignment = .leading
        column.spacing = 13
        // The shorter column keeps its lines together.
        for view in [grid, column] as [NSView] { view.setContentHuggingPriority(.required, for: .vertical) }
        column.setHuggingPriority(.required, for: .vertical)
        return column
    }
}
