import AppKit
import IOSurface
import ScreenshotKit

/// What the camera sees, with a white ring around it. Without a picture it is a quiet disc of glass with a symbol.
final class CameraView: NSView {
    private static let ring: CGFloat = 3
    /// Of the shape that is not a circle, compared with its side.
    private static let roundness: CGFloat = 0.23

    private let symbol = NSImageView()
    private let disc = NSView()
    private let glass: GlassView
    private let screen = NSView()
    private let picture = CALayer()
    private var shape = CameraShape.circle
    private var symbolSize: CGFloat = 0

    override var isFlipped: Bool { true }

    init() {
        symbol.translatesAutoresizingMaskIntoConstraints = false
        disc.addSubview(symbol)
        NSLayoutConstraint.activate([
            symbol.centerXAnchor.constraint(equalTo: disc.centerXAnchor), symbol.centerYAnchor.constraint(equalTo: disc.centerYAnchor),
        ])
        glass = GlassView(disc, insets: NSEdgeInsets(), cornerRadius: 0)
        super.init(frame: .zero)
        appearance = NSAppearance(named: .darkAqua)
        // White on glass has to be readable above a white page, too.
        disc.wantsLayer = true
        disc.layer?.backgroundColor = NSColor.black.withAlphaComponent(0.5).cgColor
        symbol.contentTintColor = .white.withAlphaComponent(0.85)
        symbol.setAccessibilityElement(false)
        for view in [glass, screen] as [NSView] { addSubview(view) }
        screen.wantsLayer = true
        screen.layer?.masksToBounds = true
        screen.layer?.borderWidth = Self.ring
        screen.layer?.borderColor = .white
        picture.contentsGravity = .resizeAspectFill
        picture.masksToBounds = true
        screen.layer?.addSublayer(picture)
        showSymbol("video.fill")
        setAccessibilityElement(true)
        setAccessibilityRole(.image)
        setAccessibilityLabel(L("record.camera.picture"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Straight from the memory of the camera, never a copy.
    func show(_ surface: IOSurface?) {
        let isFirst = picture.contents == nil && surface != nil
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        picture.contents = surface
        CATransaction.commit()
        if surface == nil {
            glass.isHidden = false
            showSymbol("video.slash.fill")
        }
        guard isFirst else { return }
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 0
        fade.duration = 0.2
        CATransaction.begin()
        // Nobody sees it any more, but it would go on following whatever is behind the window.
        CATransaction.setCompletionBlock { [weak self] in
            if self?.picture.contents != nil { self?.glass.isHidden = true }
        }
        picture.add(fade, forKey: "fade")
        CATransaction.commit()
    }

    func show(_ shape: CameraShape, isMirrored: Bool, isAnimated: Bool) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        picture.setAffineTransform(CGAffineTransform(scaleX: isMirrored ? -1 : 1, y: 1))
        CATransaction.commit()
        guard shape != self.shape else { return }
        let before = screen.layer?.presentation()?.cornerRadius ?? radius
        self.shape = shape
        needsLayout = true
        layoutSubtreeIfNeeded()
        window?.invalidateShadow()
        guard isAnimated else { return }
        let change = CABasicAnimation(keyPath: "cornerRadius")
        change.fromValue = before
        change.duration = 0.2
        change.timingFunction = CAMediaTimingFunction(name: .easeOut)
        screen.layer?.add(change, forKey: "shape")
    }

    private var radius: CGFloat { bounds.width * (shape == .circle ? 0.5 : Self.roundness) }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for view in [glass, screen] as [NSView] { view.frame = bounds }
        glass.cornerRadius = radius
        for layer in [disc.layer, screen.layer] {
            layer?.cornerRadius = radius
            layer?.cornerCurve = shape == .circle ? .circular : .continuous
        }
        // Its frame would mean nothing while it is mirrored.
        picture.bounds = CGRect(origin: .zero, size: bounds.size)
        picture.position = CGPoint(x: bounds.midX, y: bounds.midY)
        CATransaction.commit()
        let size = max((bounds.width * 0.2).rounded(), 1)
        guard size != symbolSize else { return }
        symbolSize = size
        symbol.symbolConfiguration = .init(pointSize: size, weight: .medium)
    }

    private func showSymbol(_ name: String) { symbol.image = NSImage(systemSymbolName: name, accessibilityDescription: nil) }

    // MARK: Input

    // Everything that happens here means the whole window, which never becomes the one with the keyboard.

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }
    override func mouseDown(with event: NSEvent) { window?.mouseDown(with: event) }
    override func mouseDragged(with event: NSEvent) { window?.mouseDragged(with: event) }
    override func mouseUp(with event: NSEvent) { window?.mouseUp(with: event) }
    override func rightMouseDown(with event: NSEvent) { window?.rightMouseDown(with: event) }
    override func scrollWheel(with event: NSEvent) { window?.scrollWheel(with: event) }
    override func magnify(with event: NSEvent) { window?.magnify(with: event) }
}
