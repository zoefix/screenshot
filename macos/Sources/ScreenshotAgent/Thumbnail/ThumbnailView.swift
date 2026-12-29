import AppKit
import ScreenshotKit

/// A clean picture until the pointer arrives; then its actions appear. Can be dragged into any app.
final class ThumbnailView: NSView, NSDraggingSource {
    enum Action { case copy, save, open, close, dragged }

    var onAction: ((Action) -> Void)?

    private let thumbnail: Thumbnail
    private let seconds: Int
    private let shadowLayer = CALayer()
    private let picture = CALayer()
    private let veil = CAGradientLayer()
    /// Built when the pointer first arrives: most thumbnails leave without having been touched.
    private var controls: NSView?
    private let message = NSTextField.plain(size: 13.5, weight: .semibold, color: .white)
    private var timer: Task<Void, Never>?
    private var isDragging = false
    private var swipe: CGFloat = 0

    override var isFlipped: Bool { true }

    init(_ thumbnail: Thumbnail, seconds: Int) {
        self.thumbnail = thumbnail
        self.seconds = seconds
        super.init(frame: .zero)
        wantsLayer = true
        buildPicture()
        message.alignment = .center
        message.isHidden = true
        addSubview(message)
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(L("thumbnail.name"))
        let actions: [(String, Action)] = [(L("action.copy"), .copy), (L("action.save"), .save), (L("action.close"), .close)]
        setAccessibilityCustomActions(actions.map { name, action in
            NSAccessibilityCustomAction(name: name) { [weak self] in
                self?.onAction?(action)
                return true
            }
        })
        startTimer()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// The picture without the room for its shadow.
    private var card: CGRect {
        let margin = ThumbnailLayout.shadow
        return CGRect(x: margin, y: margin, width: max(0, bounds.width - 2 * margin), height: max(0, bounds.height - 2 * margin))
    }

    private func buildPicture() {
        shadowLayer.shadowColor = .black
        shadowLayer.shadowOpacity = 0.45
        shadowLayer.shadowRadius = 14
        shadowLayer.shadowOffset = CGSize(width: 0, height: 10)
        picture.contents = thumbnail.image.surface
        picture.contentsGravity = .resizeAspectFill
        picture.backgroundColor = NSColor.windowBackgroundColor.cgColor
        picture.masksToBounds = true
        picture.borderWidth = 1
        picture.borderColor = NSColor.white.withAlphaComponent(0.55).cgColor
        veil.colors = [CGColor(red: 0.1, green: 0.12, blue: 0.27, alpha: 0.8), CGColor(red: 0.18, green: 0.15, blue: 0.32, alpha: 0.74)]
        veil.opacity = 0
        for layer in [picture, veil] {
            layer.cornerRadius = 16
            layer.cornerCurve = .continuous
        }
        for sublayer in [shadowLayer, picture, veil] { layer?.addSublayer(sublayer) }
    }

    private func buildControls() -> NSView {
        let controls = NSView(frame: card)
        let copy = PillButton(L("action.copy"), isProminent: true, target: self, action: #selector(copyImage))
        let save = PillButton(L("action.save"), isProminent: false, target: self, action: #selector(saveImage))
        let stack = NSStackView(views: [copy, save])
        stack.orientation = .vertical
        stack.spacing = 8
        let close = BarButton(symbol: "xmark", label: L("action.close"), target: self, action: #selector(closeThumbnail))
        let glass = GlassView(close, insets: NSEdgeInsets(), cornerRadius: BarButton.side / 2)
        for view in [stack, glass] {
            view.translatesAutoresizingMaskIntoConstraints = false
            controls.addSubview(view)
        }
        NSLayoutConstraint.activate([
            stack.centerXAnchor.constraint(equalTo: controls.centerXAnchor), stack.centerYAnchor.constraint(equalTo: controls.centerYAnchor),
            glass.topAnchor.constraint(equalTo: controls.topAnchor, constant: 7), glass.leadingAnchor.constraint(equalTo: controls.leadingAnchor, constant: 7),
        ])
        controls.appearance = NSAppearance(named: .darkAqua)
        controls.alphaValue = 0
        addSubview(controls, positioned: .below, relativeTo: message)
        return controls
    }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for layer in [shadowLayer, picture, veil] { layer.frame = card }
        shadowLayer.shadowPath = CGPath(roundedRect: CGRect(origin: .zero, size: card.size), cornerWidth: 16, cornerHeight: 16, transform: nil)
        CATransaction.commit()
        controls?.frame = card
        message.frame = CGRect(x: card.minX, y: card.midY - 10, width: card.width, height: 20)
    }

    // MARK: Pointer

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: card, options: [.mouseEnteredAndExited, .activeAlways], owner: self))
    }

    override func hitTest(_ point: NSPoint) -> NSView? {
        // The shadow around the card belongs to whatever lies below it.
        guard let superview, card.contains(convert(point, from: superview)) else { return nil }
        return super.hitTest(point)
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseEntered(with event: NSEvent) {
        stopTimer()
        setControls(visible: true)
    }

    override func mouseExited(with event: NSEvent) {
        setControls(visible: false)
        if !isDragging { startTimer() }
    }

    override func mouseUp(with event: NSEvent) { if event.clickCount == 2 { onAction?(.open) } }

    override func scrollWheel(with event: NSEvent) {
        guard event.phase != [] || event.momentumPhase == [] else { return }
        swipe = event.phase == .began ? 0 : swipe + event.scrollingDeltaX * (event.isDirectionInvertedFromDevice ? 1 : -1)
        if abs(swipe) > 50 {
            swipe = 0
            onAction?(.close)
        }
    }

    override func mouseDragged(with event: NSEvent) {
        guard !isDragging else { return }
        isDragging = true
        let item = NSDraggingItem(pasteboardWriter: thumbnail.file as NSURL)
        item.setDraggingFrame(card, contents: thumbnail.image.image().map { NSImage(cgImage: $0, size: card.size) })
        setControls(visible: false)
        beginDraggingSession(with: [item], event: event, source: self)
    }

    func draggingSession(_ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext) -> NSDragOperation { .copy }

    func draggingSession(_ session: NSDraggingSession, endedAt screenPoint: NSPoint, operation: NSDragOperation) {
        isDragging = false
        if operation.isEmpty { startTimer() } else { onAction?(.dragged) }
    }

    // MARK: Actions

    @objc private func copyImage() { onAction?(.copy) }
    @objc private func saveImage() { onAction?(.save) }
    @objc private func closeThumbnail() { onAction?(.close) }

    /// Replaces the buttons with a short word.
    func confirm(_ text: String) {
        controls?.isHidden = true
        veil.opacity = 1
        message.stringValue = text
        message.isHidden = false
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [.announcement: text])
    }

    func startTimer() {
        timer?.cancel()
        timer = Task { [weak self, seconds] in
            try? await Task.sleep(for: .seconds(seconds))
            if !Task.isCancelled { self?.onAction?(.close) }
        }
    }

    func stopTimer() {
        timer?.cancel()
        timer = nil
    }

    func release() {
        stopTimer()
        picture.contents = nil
        onAction = nil
    }

    private func setControls(visible: Bool) {
        guard message.isHidden else { return }
        if controls == nil, visible { controls = buildControls() }
        guard let controls else { return }
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.12)
        veil.opacity = visible ? 1 : 0
        CATransaction.commit()
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.12
            controls.animator().alphaValue = visible ? 1 : 0
        }
    }
}

/// A capsule with a word in it.
private final class PillButton: NSButton {
    private let isProminent: Bool

    init(_ title: String, isProminent: Bool, target: AnyObject, action: Selector) {
        self.isProminent = isProminent
        super.init(frame: .zero)
        self.target = target
        self.action = action
        isBordered = false
        wantsLayer = true
        layer?.cornerRadius = 16
        layer?.borderWidth = 0.75
        layer?.borderColor = NSColor.white.withAlphaComponent(0.3).cgColor
        attributedTitle = NSAttributedString(string: title, attributes: [
            .font: NSFont.systemFont(ofSize: 13.5, weight: .semibold), .foregroundColor: NSColor.white,
        ])
        heightAnchor.constraint(equalToConstant: 32).isActive = true
        widthAnchor.constraint(equalToConstant: max(92, ceil(attributedTitle.size().width) + 32)).isActive = true
        refresh()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isHighlighted: Bool { didSet { refresh() } }

    private func refresh() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let base = isProminent ? NSColor.controlAccentColor : NSColor.white.withAlphaComponent(0.2)
            layer?.backgroundColor = (isHighlighted ? base.blended(withFraction: 0.2, of: .black) ?? base : base).cgColor
        }
    }
}
