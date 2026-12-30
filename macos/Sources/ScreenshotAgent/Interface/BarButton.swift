import AppKit
import ScreenshotKit

/// A round button for glass toolbars. Highlights itself: the glass effect's own reaction is newer than macOS 26.
class BarButton: GlassButton {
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

    private let side: CGFloat
    private let confirms: Bool
    private let onPress: () -> Void
    private let backdrop = CALayer()
    private var ring: CAShapeLayer?
    private var face = Face.text("")
    private var confirming: Task<Void, Never>?

    /// `key` is the one that does the same. `isWide` leaves the width to the title. One that `confirms` shows a check mark for a moment
    /// after it was pressed.
    init(
        _ face: Face, label: String, key: String = "", kind: Kind = .action, side: CGFloat = BarButton.side, isWide: Bool = false,
        confirms: Bool = false, onPress: @escaping () -> Void
    ) {
        self.side = side
        self.confirms = confirms
        self.onPress = onPress
        super.init(kind, frame: CGRect(x: 0, y: 0, width: side, height: side))
        name(label, key: key)
        backdrop.cornerRadius = side / 2
        backdrop.cornerCurve = .circular
        backdrop.borderColor = .white
        layer?.addSublayer(backdrop)
        if !isWide { widthAnchor.constraint(equalToConstant: side).isActive = true }
        heightAnchor.constraint(equalToConstant: side).isActive = true
        show(face)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    func show(_ face: Face) {
        self.face = face
        confirming?.cancel()
        apply(face)
        refresh()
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

    override func press() {
        onPress()
        if confirms { confirm() }
    }

    override func layout() {
        super.layout()
        backdrop.frame = bounds
        // The image is drawn by the cell, above any sublayer only when that one is at the very back.
        backdrop.zPosition = -1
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

    override func refresh() {
        let options = AccessOptions.current
        alphaValue = isEnabled ? 1 : 0.4
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let color: NSColor = isChosen ? .controlAccentColor.underWhite : isHighlighted ? .white.withAlphaComponent(0.26)
                : isHovered && isEnabled || isFocused ? .white.withAlphaComponent(0.14) : .clear
            CATransaction.begin()
            CATransaction.setAnimationDuration(0.12)
            backdrop.backgroundColor = color.cgColor
            backdrop.borderWidth = isChosen && needsRing(options) ? 1.5 : 0
            CATransaction.commit()
        }
        contentTintColor = .white.withAlphaComponent(isChosen || isHovered || isFocused || options.isContrasting ? 1 : 0.92)
        tell(isOn: isChosen)
    }

    /// The color behind it says that it is chosen. A swatch can have the same one, and not everybody sees the difference.
    private func needsRing(_ options: AccessOptions) -> Bool {
        if case .color = face { return true }
        return options.isContrasting || options.isColorless
    }
}
