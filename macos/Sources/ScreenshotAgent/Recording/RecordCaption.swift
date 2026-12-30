import AppKit
import ScreenshotKit

/// A quiet line below the controls that says what the one in use does, and which key does the same. VoiceOver knows it from the button.
final class RecordCaption: NSView {
    /// Between the controls and the line, and around both of them. Below there is room for the shade of the line.
    static let gap: CGFloat = 8
    static let insets = NSEdgeInsets(top: 8, left: 8, bottom: 12, right: 8)

    private let label = NSTextField.plain(size: 11, color: .white)
    private let shade = SoftShade(blur: 5, margin: CGSize(width: 8, height: 1))
    private let row: NSStackView
    private var cap: NSView?
    private var isEmpty = true

    init() {
        row = NSStackView(views: [label])
        super.init(frame: .zero)
        wantsLayer = true
        layer?.addSublayer(shade.layer)
        label.setAccessibilityElement(false)
        row.spacing = 6
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        NSLayoutConstraint.activate([
            heightAnchor.constraint(equalToConstant: 18), row.centerYAnchor.constraint(equalTo: centerYAnchor),
            row.leadingAnchor.constraint(equalTo: leadingAnchor), row.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        show(nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Nil when there is nothing to explain. The line keeps its room.
    func show(_ text: String?, key: String = "") {
        cap?.removeFromSuperview()
        cap = nil
        isEmpty = text == nil
        label.stringValue = text ?? " "
        needsLayout = true
        guard text != nil, !key.isEmpty else { return }
        let cap = KeyHints.cap(key)
        row.insertArrangedSubview(cap, at: 0)
        self.cap = cap
    }

    override func layout() {
        super.layout()
        shade.lie(behind: isEmpty ? .zero : bounds)
    }
}
