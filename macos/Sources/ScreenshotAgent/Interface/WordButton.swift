import AppKit

/// Words in a glass toolbar that can be pressed. They highlight themselves like a `BarButton`.
class WordButton: NSButton {
    /// Called with true when the pointer enters, and with false when it leaves.
    var onFocusChange: ((Bool) -> Void)?

    private let onPress: () -> Void
    private let height: CGFloat
    private let padding: CGFloat
    /// How bright the capsule is while nobody touches it, from 0 to 1.
    private let rest: CGFloat
    private let backdrop = CALayer()
    private var isHovered = false { didSet { refresh() } }

    init(height: CGFloat = BarButton.side, padding: CGFloat = 12, rest: CGFloat = 0, onPress: @escaping () -> Void = {}) {
        self.onPress = onPress
        self.height = height
        self.padding = padding
        self.rest = rest
        super.init(frame: CGRect(x: 0, y: 0, width: 2 * padding, height: height))
        target = self
        action = #selector(press)
        isBordered = false
        title = ""
        imagePosition = .noImage
        imageHugsTitle = true
        contentTintColor = .white
        wantsLayer = true
        backdrop.cornerRadius = height / 2
        backdrop.zPosition = -1
        layer?.addSublayer(backdrop)
        for direction in [NSLayoutConstraint.Orientation.horizontal, .vertical] {
            setContentHuggingPriority(.required, for: direction)
            setContentCompressionResistancePriority(.required, for: direction)
        }
        refresh()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Without a name of its own, VoiceOver reads the words.
    func show(_ words: NSAttributedString, name: String? = nil) {
        attributedTitle = words
        setAccessibilityLabel(name ?? words.string)
        invalidateIntrinsicContentSize()
    }

    static func words(_ text: String, size: CGFloat = 13, opacity: CGFloat = 1) -> NSAttributedString {
        NSAttributedString(string: text, attributes: [
            .font: NSFont.systemFont(ofSize: size, weight: .semibold), .foregroundColor: NSColor.white.withAlphaComponent(opacity),
        ])
    }

    @objc private func press() { onPress() }

    override var isHighlighted: Bool { didSet { refresh() } }
    override var isEnabled: Bool { didSet { alphaValue = isEnabled ? 1 : 0.4 } }
    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsetsZero }
    override var focusRingMaskBounds: NSRect { bounds }
    override func drawFocusRingMask() { NSBezierPath(roundedRect: bounds, xRadius: height / 2, yRadius: height / 2).fill() }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override var intrinsicContentSize: NSSize {
        let symbol = imagePosition == .noImage ? 0 : (image?.size.width ?? 0) + 5
        return NSSize(width: ceil(attributedTitle.size().width) + symbol + 2 * padding, height: height)
    }

    override func layout() {
        super.layout()
        backdrop.frame = bounds
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeAlways], owner: self))
    }

    override func mouseEntered(with event: NSEvent) {
        isHovered = true
        onFocusChange?(true)
    }

    override func mouseExited(with event: NSEvent) {
        isHovered = false
        onFocusChange?(false)
    }

    private func refresh() {
        let light: CGFloat = isHighlighted ? 0.26 : isHovered && isEnabled ? 0.12 : 0
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.12)
        backdrop.backgroundColor = CGColor(gray: 1, alpha: min(rest + light, 1))
        CATransaction.commit()
    }
}
