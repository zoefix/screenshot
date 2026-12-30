import AppKit
import ScreenshotKit

/// Says above a picture what it is: a name, and more quietly the language. A soft shade keeps the words readable, whatever is
/// behind them.
final class CardTitle: NSView {
    static let height: CGFloat = 20

    private let name = NSTextField.plain(size: 13.5, weight: .semibold, color: .white)
    private let language = NSTextField.plain(size: 12.5, color: .white.withAlphaComponent(0.82))
    private let shade = SoftShade()

    override var isFlipped: Bool { true }

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        layer?.addSublayer(shade.layer)
        for label in [name, language] { addSubview(label) }
        setAccessibilityElement(true)
        setAccessibilityRole(.staticText)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// The pointer belongs to whatever is behind.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func accessibilityChildren() -> [Any]? { [] }

    func show(_ title: String, language tag: String?) {
        name.stringValue = title
        language.stringValue = tag ?? ""
        setAccessibilityLabel([title, tag].compactMap(\.self).joined(separator: " "))
        needsLayout = true
    }

    /// `corner` is the top left corner of the picture below it, `width` that of the picture.
    func place(above corner: CGPoint, width: CGFloat) {
        frame = CGRect(x: corner.x, y: corner.y - PairLayout.titleHeight, width: width, height: Self.height)
    }

    override func layout() {
        super.layout()
        let first = name.fittingSize, second = language.fittingSize, start: CGFloat = 4
        let room = max(bounds.width - start, 0), width = min(first.width, room)
        name.frame = CGRect(x: start, y: (bounds.height - first.height) / 2, width: width, height: first.height)
        let rest = min(second.width, max(room - width - 7, 0))
        // On the same line as the name, although its letters are smaller.
        language.frame = CGRect(x: start + width + 7, y: (bounds.height - second.height) / 2 + 0.5, width: rest, height: second.height)
        shade.lie(behind: CGRect(x: start, y: 0, width: width + (rest > 0 ? 7 + rest : 0), height: bounds.height))
    }
}
