import AppKit

/// A quiet line below the controls that says what the one under the pointer does, and which key does the same.
final class RecordCaption: NSView {
    /// Between the controls and the line, and around both of them.
    static let gap: CGFloat = 8
    static let insets = NSEdgeInsets(top: 8, left: 8, bottom: 4, right: 8)

    private let label = NSTextField.plain(size: 11, color: .white.withAlphaComponent(0.92))
    private let row: NSStackView
    private var cap: NSView?

    init() {
        row = NSStackView(views: [label])
        super.init(frame: .zero)
        // Whatever is below it may be white.
        let shadow = NSShadow()
        shadow.shadowColor = .black.withAlphaComponent(0.6)
        shadow.shadowBlurRadius = 3
        label.shadow = shadow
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
        label.stringValue = text ?? " "
        guard text != nil, !key.isEmpty else { return }
        let cap = KeyHints.cap(key)
        row.insertArrangedSubview(cap, at: 0)
        self.cap = cap
    }
}
