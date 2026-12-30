import AppKit

/// A word in a bar that opens a menu.
final class BarMenuButton: BarButton {
    private let menuToShow: () -> NSMenu

    init(_ menu: @escaping () -> NSMenu) {
        menuToShow = menu
        super.init(.text(""), label: "", isWide: true) {}
        setAccessibilityRole(.popUpButton)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// `name` says what the word is about.
    func show(_ word: String, as name: String) {
        title = word
        attributedTitle = NSAttributedString(
            string: word + " ", attributes: [.font: NSFont.systemFont(ofSize: 12.5, weight: .semibold), .foregroundColor: NSColor.white])
        image = NSImage(systemSymbolName: "chevron.down", accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 8.5, weight: .bold))
        imagePosition = .imageTrailing
        setAccessibilityLabel(name)
        setAccessibilityValue(word)
        invalidateIntrinsicContentSize()
    }

    override var intrinsicContentSize: NSSize { NSSize(width: ceil(attributedTitle.size().width) + 28, height: BarButton.side) }

    override func press() { menuToShow().popUp(positioning: nil, at: CGPoint(x: 0, y: isFlipped ? bounds.maxY + 6 : -6), in: self) }
    override func mouseDown(with event: NSEvent) { if isEnabled { press() } }

    override func keyDown(with event: NSEvent) { if Int(event.keyCode) == KeyCode.down { press() } else { super.keyDown(with: event) } }
}
