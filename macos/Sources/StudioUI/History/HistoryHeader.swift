import AppKit

/// Says of which day the captures below it are.
final class HistoryHeader: NSView, NSCollectionViewElement {
    static let identifier = NSUserInterfaceItemIdentifier("day")

    private let label = NSTextField(labelWithString: "")

    var title: String {
        get { label.stringValue }
        set {
            label.stringValue = newValue
            setAccessibilityLabel(newValue)
        }
    }

    override init(frame: NSRect) {
        super.init(frame: frame)
        label.font = .systemFont(ofSize: 15, weight: .semibold)
        label.lineBreakMode = .byTruncatingTail
        label.translatesAutoresizingMaskIntoConstraints = false
        addSubview(label)
        setAccessibilityElement(true)
        // The system has had a name for it only since macOS 26, but VoiceOver has always known it.
        setAccessibilityRole(NSAccessibility.Role(rawValue: "AXHeading"))
        NSLayoutConstraint.activate([
            label.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            label.trailingAnchor.constraint(lessThanOrEqualTo: trailingAnchor),
            label.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -8),
        ])
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func accessibilityChildren() -> [Any]? { [] }
}
