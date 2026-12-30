import AppKit

/// A round button for glass toolbars. Highlights itself: the glass effect's own reaction is newer than macOS 26.
class BarButton: NSButton {
    static let side: CGFloat = 28
    /// Of a piece of glass with buttons in it.
    static let barHeight: CGFloat = 36

    enum Face {
        case symbol(String)
        case text(String)
        /// A dot in the color of the text.
        case dot(CGFloat)
        case color(NSColor)
    }

    var isChosen = false { didSet { refresh() } }
    /// From 0 to 1, as a ring around the button. Nil shows none.
    var level: Double? { didSet { showLevel() } }
    /// Called with true when the pointer enters or the button gets the keyboard focus.
    var onFocusChange: ((Bool) -> Void)?

    private let side: CGFloat
    private let confirms: Bool
    private let onPress: () -> Void
    private let backdrop = CALayer()
    private var isHovered = false { didSet { refresh() } }
    private var ring: CAShapeLayer?
    private var face = Face.text("")
    private var confirming: Task<Void, Never>?

    /// `isWide` leaves the width to the title. One that `confirms` shows a check mark for a moment after it was pressed.
    init(
        _ face: Face, label: String, side: CGFloat = BarButton.side, isWide: Bool = false, confirms: Bool = false,
        onPress: @escaping () -> Void
    ) {
        self.side = side
        self.confirms = confirms
        self.onPress = onPress
        super.init(frame: NSRect(x: 0, y: 0, width: side, height: side))
        target = self
        action = #selector(press)
        isBordered = false
        setAccessibilityLabel(label)
        wantsLayer = true
        backdrop.cornerRadius = side / 2
        backdrop.cornerCurve = .circular
        layer?.addSublayer(backdrop)
        if !isWide { widthAnchor.constraint(equalToConstant: side).isActive = true }
        heightAnchor.constraint(equalToConstant: side).isActive = true
        show(face)
        refresh()
    }

    func show(_ face: Face) {
        self.face = face
        confirming?.cancel()
        apply(face)
    }

    /// Says for a moment that something has worked.
    func confirm() {
        confirming?.cancel()
        apply(.symbol("checkmark"))
        confirming = Task { [weak self] in
            guard (try? await Task.sleep(for: .seconds(1.4))) != nil, let self else { return }
            self.apply(self.face)
        }
    }

    private func apply(_ face: Face) {
        title = ""
        imagePosition = .imageOnly
        switch face {
        case .symbol(let name): image = Self.symbol(name, side)
        case .text(let text):
            imagePosition = .noImage
            attributedTitle = NSAttributedString(string: text, attributes: [
                .font: NSFont.systemFont(ofSize: side * 0.47, weight: .semibold), .foregroundColor: NSColor.white,
            ])
        case .dot(let diameter): image = Self.circle(diameter, .white, isTemplate: true)
        case .color(let color): image = Self.circle((side * 0.58).rounded(), color, isTemplate: false)
        }
    }

    /// One that is much wider than the others would look larger than they do.
    private static func symbol(_ name: String, _ side: CGFloat) -> NSImage? {
        let symbol = NSImage(systemSymbolName: name, accessibilityDescription: nil), size = side * 0.48, widest = side * 0.75
        guard let image = symbol?.withSymbolConfiguration(.init(pointSize: size, weight: .medium)) else { return nil }
        guard image.size.width > widest else { return image }
        return symbol?.withSymbolConfiguration(.init(pointSize: size * widest / image.size.width, weight: .medium))
    }

    /// The ring keeps white and black visible on any background.
    private static func circle(_ diameter: CGFloat, _ color: NSColor, isTemplate: Bool) -> NSImage {
        let image = NSImage(size: NSSize(width: diameter, height: diameter), flipped: false) { area in
            color.setFill()
            NSBezierPath(ovalIn: area.insetBy(dx: 0.5, dy: 0.5)).fill()
            guard !isTemplate else { return true }
            NSColor.white.withAlphaComponent(0.85).setStroke()
            let ring = NSBezierPath(ovalIn: area.insetBy(dx: 0.75, dy: 0.75))
            ring.lineWidth = 1.5
            ring.stroke()
            return true
        }
        image.isTemplate = isTemplate
        return image
    }

    @objc private func press() {
        onPress()
        if confirms { confirm() }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isHighlighted: Bool { didSet { refresh() } }
    override var isEnabled: Bool { didSet { refresh() } }
    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsetsZero }
    override var focusRingMaskBounds: NSRect { bounds }
    override func drawFocusRingMask() { NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill() }
    /// Some bars never take the keyboard, and their buttons have to work at the first click.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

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

    private func showLevel() {
        guard let level else {
            ring?.removeFromSuperlayer()
            ring = nil
            return
        }
        let ring = ring ?? {
            let ring = CAShapeLayer()
            ring.fillColor = nil
            ring.strokeColor = .white
            ring.lineWidth = 2
            ring.lineCap = .round
            layer?.addSublayer(ring)
            return ring
        }()
        self.ring = ring
        // From the top, clockwise.
        ring.path = CGPath(ellipseIn: bounds.insetBy(dx: 1, dy: 1), transform: nil)
        ring.frame = bounds
        ring.transform = CATransform3DMakeRotation(-.pi / 2, 0, 0, 1)
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.09)
        ring.strokeEnd = min(max(level, 0), 1)
        CATransaction.commit()
    }

    private func refresh() {
        alphaValue = isEnabled ? 1 : 0.4
        let color: NSColor = isChosen ? .controlAccentColor : isHighlighted ? .white.withAlphaComponent(0.26)
            : isHovered && isEnabled ? .white.withAlphaComponent(0.14) : .clear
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
    private let color: NSColor
    private let face: (symbol: String, title: String)
    private var confirming: Task<Void, Never>?

    init(symbol: String, title: String, color: NSColor = .controlAccentColor, target: AnyObject?, action: Selector) {
        self.color = color
        face = (symbol, title)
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
        contentTintColor = .white
        imagePosition = .imageLeading
        imageHugsTitle = true
        apply(symbol, title)
        heightAnchor.constraint(equalToConstant: BarButton.barHeight).isActive = true
        widthAnchor.constraint(equalToConstant: ceil(attributedTitle.size().width) + 48).isActive = true
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Says for a moment that it has worked. The width stays as it is.
    func confirm(_ title: String) {
        confirming?.cancel()
        apply("checkmark", title)
        confirming = Task { [weak self] in
            guard (try? await Task.sleep(for: .seconds(1.4))) != nil, let self else { return }
            self.apply(self.face.symbol, self.face.title)
        }
    }

    private func apply(_ symbol: String, _ title: String) {
        attributedTitle = NSAttributedString(string: title, attributes: [
            .font: NSFont.systemFont(ofSize: 13, weight: .semibold), .foregroundColor: NSColor.white,
        ])
        image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 11.5, weight: .bold))
        setAccessibilityLabel(title)
    }

    override var isEnabled: Bool { didSet { alphaValue = isEnabled ? 1 : 0.5 } }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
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
            let accent = color
            let light = accent.blended(withFraction: isHighlighted ? 0 : 0.18, of: .white) ?? accent
            let deep = isHighlighted ? accent.blended(withFraction: 0.18, of: .black) ?? accent : accent
            fill.colors = isFlipped ? [light.cgColor, deep.cgColor] : [deep.cgColor, light.cgColor]
            fill.borderColor = NSColor.white.withAlphaComponent(0.28).cgColor
            fill.shadowColor = accent.cgColor
        }
    }
}
