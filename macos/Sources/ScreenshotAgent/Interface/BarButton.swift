import AppKit

/// A round icon button for glass toolbars. Highlights itself: the glass effect's own reaction is newer than macOS 26.
final class BarButton: NSButton {
    static let side: CGFloat = 28
    /// Of a piece of glass with buttons in it.
    static let barHeight: CGFloat = 36

    var isChosen = false { didSet { refresh() } }
    /// Called with true when the pointer enters or the button gets the keyboard focus.
    var onFocusChange: ((Bool) -> Void)?

    private let backdrop = CALayer()
    private var isHovered = false { didSet { refresh() } }

    init(symbol: String, label: String, target: AnyObject?, action: Selector) {
        super.init(frame: NSRect(x: 0, y: 0, width: Self.side, height: Self.side))
        self.target = target
        self.action = action
        image = NSImage(systemSymbolName: symbol, accessibilityDescription: label)?
            .withSymbolConfiguration(.init(pointSize: 13.5, weight: .medium))
        imagePosition = .imageOnly
        isBordered = false
        setAccessibilityLabel(label)
        wantsLayer = true
        backdrop.cornerRadius = Self.side / 2
        backdrop.cornerCurve = .circular
        layer?.addSublayer(backdrop)
        widthAnchor.constraint(equalToConstant: Self.side).isActive = true
        heightAnchor.constraint(equalToConstant: Self.side).isActive = true
        refresh()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isHighlighted: Bool { didSet { refresh() } }
    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsetsZero }
    override var focusRingMaskBounds: NSRect { bounds }
    override func drawFocusRingMask() { NSBezierPath(ovalIn: bounds).fill() }

    override func layout() {
        super.layout()
        backdrop.frame = bounds
        // The image is drawn by the cell, above any sublayer only when that one is at the very back.
        backdrop.zPosition = -1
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
        let color: NSColor = isChosen ? .controlAccentColor : isHighlighted ? .white.withAlphaComponent(0.26)
            : isHovered ? .white.withAlphaComponent(0.14) : .clear
        effectiveAppearance.performAsCurrentDrawingAppearance {
            CATransaction.begin()
            CATransaction.setAnimationDuration(0.12)
            backdrop.backgroundColor = color.cgColor
            CATransaction.commit()
        }
        contentTintColor = .white.withAlphaComponent(isChosen || isHovered ? 1 : 0.92)
        setAccessibilityValue(isChosen ? 1 : 0)
    }
}

/// The one button that stands out: what Return does.
final class ProminentButton: NSButton {
    var onFocusChange: ((Bool) -> Void)?
    private let fill = CAGradientLayer()

    init(symbol: String, title: String, target: AnyObject?, action: Selector) {
        super.init(frame: .zero)
        self.target = target
        self.action = action
        isBordered = false
        wantsLayer = true
        layer?.insertSublayer(fill, at: 0)
        fill.zPosition = -1
        fill.borderWidth = 0.75
        fill.shadowOffset = CGSize(width: 0, height: 2)
        fill.shadowRadius = 6
        fill.shadowOpacity = 0.35
        attributedTitle = NSAttributedString(string: title, attributes: [
            .font: NSFont.systemFont(ofSize: 13, weight: .semibold), .foregroundColor: NSColor.white,
        ])
        image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 11.5, weight: .bold))
        contentTintColor = .white
        imagePosition = .imageLeading
        imageHugsTitle = true
        setAccessibilityLabel(title)
        heightAnchor.constraint(equalToConstant: BarButton.barHeight).isActive = true
        widthAnchor.constraint(equalToConstant: ceil(attributedTitle.size().width) + 48).isActive = true
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isHighlighted: Bool { didSet { updateFill() } }
    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsetsZero }
    override var focusRingMaskBounds: NSRect { bounds }
    override func drawFocusRingMask() { NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill() }

    override func layout() {
        super.layout()
        fill.frame = bounds
        fill.cornerRadius = bounds.height / 2
        updateFill()
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeAlways], owner: self))
    }

    override func mouseEntered(with event: NSEvent) { onFocusChange?(true) }
    override func mouseExited(with event: NSEvent) { onFocusChange?(false) }

    private func updateFill() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let accent = NSColor.controlAccentColor
            let light = accent.blended(withFraction: isHighlighted ? 0 : 0.18, of: .white) ?? accent
            let deep = isHighlighted ? accent.blended(withFraction: 0.18, of: .black) ?? accent : accent
            fill.colors = isFlipped ? [light.cgColor, deep.cgColor] : [deep.cgColor, light.cgColor]
            fill.borderColor = NSColor.white.withAlphaComponent(0.28).cgColor
            fill.shadowColor = accent.cgColor
        }
    }
}
