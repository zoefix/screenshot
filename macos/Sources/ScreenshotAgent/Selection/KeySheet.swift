import AppKit
import ScreenshotKit

/// Every key of the selection at one glance, for as long as `?` is held down.
final class KeySheet: NSView {
    private typealias Line = (key: String, label: String)

    /// The same for VoiceOver, which cannot take a glance at anything.
    let spokenText: String

    init() {
        let choosing: [Line] = [
            ("⇥", L("keys.level")), ("⇧", L("keys.proportional")), ("⌥", L("keys.fromCenter")), ("␣", L("keys.move")),
            ("← ↑ ↓ →", L("keys.arrows")), ("C", L("keys.copyColor")), ("M", L("keys.ruler")), ("↩", L("keys.display")),
        ]
        let actions: [SelectionBar.Action] = [.copy, .save, .edit, .pin, .read, .translate, .scroll, .record]
        let selected: [Line] = actions.map { ($0.key, $0.name) } + [
            ("F", L("action.style")), ("D", L("access.size.type")), ("1 – 0", L("keys.tools")), ("␣", L("access.mark.place")),
            ("⇥", L("access.walk")), ("I", L("marks.pickColor")), ("⌘Z", L("action.undo")), ("⌘ ← ↑ ↓ →", L("keys.resize")),
            ("⇧", L("keys.add")), ("esc", L("action.cancel")),
        ]
        let columns: [(title: String, lines: [Line])] = [(L("keys.choosing"), choosing), (L("keys.selected"), selected)]
        spokenText = columns.map { title, lines in
            ([title] + lines.map { SpokenKeys.text(for: $0.key) + ": " + $0.label }).joined(separator: "\n")
        }.joined(separator: "\n")
        super.init(frame: .zero)
        let row = NSStackView(views: columns.map { Self.column($0.title, $0.lines) })
        row.alignment = .top
        row.spacing = 40
        let glass = GlassView(row, insets: NSEdgeInsets(top: 22, left: 28, bottom: 24, right: 30), cornerRadius: 24, isDark: true)
        glass.translatesAutoresizingMaskIntoConstraints = false
        addSubview(glass)
        NSLayoutConstraint.activate([
            glass.topAnchor.constraint(equalTo: topAnchor), glass.bottomAnchor.constraint(equalTo: bottomAnchor),
            glass.leadingAnchor.constraint(equalTo: leadingAnchor), glass.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityElement(true)
        setAccessibilityRole(.staticText)
        setAccessibilityLabel(L("keys.all"))
        setAccessibilityValue(spokenText)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func accessibilityChildren() -> [Any]? { [] }

    private static func column(_ title: String, _ lines: [Line]) -> NSView {
        let heading = NSTextField.plain(size: 12, weight: .semibold, color: .white.withAlphaComponent(0.76))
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
