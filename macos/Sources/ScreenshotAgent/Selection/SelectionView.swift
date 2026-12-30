import AppKit
import Canvas
import ScreenshotKit

/// Draws the frozen picture of one display with the selection on top, and passes input on to the session.
final class SelectionView: NSView {
    struct Appearance: Equatable {
        /// In desktop points; nil shows the whole display darkened.
        var rect: CGRect?
        var cornerRadius: CGFloat = 0
        var hasHandles = false
        /// A proposal that a click would select, not a selection yet.
        var isCandidate = false
        /// Areas that were selected before this one.
        var others: [CGRect] = []
        var isOutlined = true
    }

    let display: Display
    weak var session: SelectionSession?

    private let shade = CAShapeLayer()
    private let outline = CAShapeLayer()
    private let handles: [CALayer]
    private var shown = Appearance()
    private lazy var elements = SelectionElements(self)

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    init(display: Display, picture: Bitmap?) {
        self.display = display
        handles = AreaModel.Handle.allCases.map { _ in CALayer() }
        super.init(frame: CGRect(origin: .zero, size: display.frame.size))
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        if let picture { show(picture) }
        shade.fillRule = .evenOdd
        shade.fillColor = NSColor.black.withAlphaComponent(0.46).cgColor
        outline.fillColor = nil
        outline.strokeColor = .white
        outline.shadowColor = .black
        outline.shadowOpacity = 0.35
        outline.shadowRadius = 1.5
        outline.shadowOffset = .zero
        for sublayer in [shade, outline] {
            sublayer.frame = bounds
            layer?.addSublayer(sublayer)
        }
        for handle in handles {
            handle.bounds = CGRect(x: 0, y: 0, width: 10, height: 10)
            handle.cornerRadius = 5
            handle.backgroundColor = .white
            handle.shadowOpacity = 0.4
            handle.shadowRadius = 2
            handle.shadowOffset = CGSize(width: 0, height: 0.5)
            handle.isHidden = true
            layer?.addSublayer(handle)
        }
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .cursorUpdate, .activeAlways, .inVisibleRect], owner: self))
        setAccessibilityElement(true)
        setAccessibilityRole(.layoutArea)
        setAccessibilityLabel(L("selection.window"))
        setAccessibilityHelp(L("access.selection.help"))
        apply(shown, duration: 0)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// The windows or the area, and then everything around it.
    override func accessibilityChildren() -> [Any]? {
        guard let session else { return nil }
        return (elements.all(in: session) as [Any]) + (super.accessibilityChildren() ?? [])
    }

    /// Darkens the display; everything else appears at once.
    func fadeIn() {
        guard !AccessOptions.current.isCalm else { return }
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 0
        fade.duration = 0.12
        shade.add(fade, forKey: "fade")
    }

    func update(_ appearance: Appearance) {
        guard appearance != shown else { return }
        // Only the jump from one proposal to the next glides; anything following the pointer must stick to it.
        let glides = appearance.isCandidate && shown.isCandidate && shown.rect != nil && appearance.rect != nil
            && !AccessOptions.current.isCalm
        apply(appearance, duration: glides ? 0.12 : 0)
        shown = appearance
    }

    /// For a picture that came later than the view: of another display, or because the user wants to draw after all.
    func show(_ picture: Bitmap) {
        layer?.contents = picture.surface
        layer?.contentsGravity = .resize
        window?.isOpaque = true
    }

    /// Marks lie above the picture but below the frame of the selection, their own handles above everything.
    func insert(marks: CALayer, decoration: CALayer) {
        layer?.insertSublayer(marks, below: outline)
        layer?.insertSublayer(decoration, above: handles.last)
    }

    func release() {
        layer?.contents = nil
        session = nil
    }

    func local(_ rect: CGRect) -> CGRect { rect.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY) }

    private func apply(_ appearance: Appearance, duration: CFTimeInterval) {
        let area = appearance.rect.map(local)
        let visible = area.map { $0.intersects(bounds) } ?? false
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let hole = area.map { RoundedPath.path($0, radius: appearance.cornerRadius, inside: bounds) } ?? CGPath(rect: bounds, transform: nil)
        set(shade, adding(appearance.others, to: hole, radius: appearance.cornerRadius), duration)
        outline.isHidden = !visible || !appearance.isOutlined
        if let area {
            let width: CGFloat = (appearance.isCandidate ? 2.5 : 1.5) + (AccessOptions.current.isContrasting ? 1.5 : 0)
            outline.lineWidth = width
            outline.strokeColor = appearance.isCandidate ? NSColor.controlAccentColor.cgColor : .white
            set(outline, RoundedPath.path(area.insetBy(dx: width / 2, dy: width / 2), radius: max(0, appearance.cornerRadius - width / 2)), duration)
        }
        for (handle, layer) in zip(AreaModel.Handle.allCases, handles) {
            layer.isHidden = !appearance.hasHandles || !visible
            if let area { layer.position = position(of: handle, on: area, cornerRadius: appearance.cornerRadius) }
        }
        CATransaction.commit()
    }

    private func adding(_ others: [CGRect], to hole: CGPath, radius: CGFloat) -> CGPath {
        guard !others.isEmpty, let path = hole.mutableCopy() else { return hole }
        for other in others { RoundedPath.add(local(other), radius: radius, to: path) }
        return path
    }

    /// On the outline, also where that is round.
    private func position(of handle: AreaModel.Handle, on area: CGRect, cornerRadius: CGFloat) -> CGPoint {
        let anchor = handle.anchor, isCorner = anchor.x != 0.5 && anchor.y != 0.5
        let inset = isCorner ? RoundedPath.cornerInset(of: area, radius: cornerRadius) : 0
        return CGPoint(
            x: area.minX + area.width * anchor.x + inset * (1 - 2 * anchor.x),
            y: area.minY + area.height * anchor.y + inset * (1 - 2 * anchor.y))
    }

    private func set(_ layer: CAShapeLayer, _ path: CGPath, _ duration: CFTimeInterval) {
        if duration > 0, let current = layer.presentation()?.path ?? layer.path {
            let glide = CABasicAnimation(keyPath: "path")
            glide.fromValue = current
            glide.toValue = path
            glide.duration = duration
            glide.timingFunction = CAMediaTimingFunction(name: .easeOut)
            layer.add(glide, forKey: "path")
        } else {
            layer.removeAnimation(forKey: "path")
        }
        layer.path = path
    }

    // MARK: Input

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseMoved(with event: NSEvent) { session?.pointerMoved(event) }
    override func mouseEntered(with event: NSEvent) { session?.pointerMoved(event) }
    override func cursorUpdate(with event: NSEvent) { session?.updateCursor() }
    override func mouseDown(with event: NSEvent) { session?.pointerDown(event) }
    override func mouseDragged(with event: NSEvent) { session?.pointerDragged(event) }
    override func mouseUp(with event: NSEvent) { session?.pointerUp(event) }
    override func rightMouseDown(with event: NSEvent) { session?.stepBack() }
    override func flagsChanged(with event: NSEvent) { session?.modifiersChanged(event) }
    override func keyUp(with event: NSEvent) { session?.keyReleased(event) }

    override func keyDown(with event: NSEvent) {
        if !handleKey(event) { NSSound.beep() }
    }

    func handleKey(_ event: NSEvent) -> Bool {
        guard event.type == .keyDown else { return false }
        return session?.keyPressed(event) ?? false
    }

    override func insertTab(_ sender: Any?) {}
    override func insertBacktab(_ sender: Any?) {}
}
