import AppKit
import ScreenshotKit

/// A clean picture until the pointer arrives; then its actions appear. Can be dragged into any app.
final class ThumbnailView: NSView, NSDraggingSource {
    enum Action { case copy, save, open, edit, pin, read, share, reveal, close, dragged }

    var onAction: ((Action) -> Void)?

    private let thumbnail: Thumbnail
    private let seconds: Int
    private let shadowLayer = CALayer()
    private let picture = CALayer()
    /// The picture out of focus, made when the pointer first arrives.
    private let haze = CALayer()
    private let veil = CAGradientLayer()
    /// Built when the pointer first arrives: most thumbnails leave without having been touched.
    private var controls: NSView?
    private let message = NSTextField.plain(size: 13.5, weight: .semibold, color: .white)
    private var length: NSView?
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
        if let seconds = thumbnail.movieSeconds { showLength(seconds) }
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
        haze.contentsGravity = .resizeAspectFill
        haze.masksToBounds = true
        haze.opacity = 0
        veil.colors = [CGColor(red: 0.16, green: 0.2, blue: 0.42, alpha: 0.66), CGColor(red: 0.3, green: 0.26, blue: 0.48, alpha: 0.56)]
        veil.opacity = 0
        for layer in [picture, haze, veil] {
            layer.cornerRadius = 16
            layer.cornerCurve = .continuous
        }
        for sublayer in [shadowLayer, picture, haze, veil] { layer?.addSublayer(sublayer) }
    }

    private func buildControls() -> NSView {
        let controls = NSView(frame: card)
        let copy = PillButton(L("action.copy"), isProminent: true, target: self, action: #selector(copyImage))
        // A movie is in the user's folder already.
        let other = isMovie ? PillButton(L("thumbnail.trim"), isProminent: false, target: self, action: #selector(trimMovie))
            : PillButton(L("action.save"), isProminent: false, target: self, action: #selector(saveImage))
        let stack = NSStackView(views: [copy, other])
        stack.orientation = .vertical
        stack.spacing = 8
        stack.translatesAutoresizingMaskIntoConstraints = false
        controls.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.centerXAnchor.constraint(equalTo: controls.centerXAnchor), stack.centerYAnchor.constraint(equalTo: controls.centerYAnchor),
        ])
        let isRoomy = ThumbnailLayout.hasCorners(card.size) && thumbnail.capture != nil
        let corners: [(symbol: String, name: String, action: Action, x: CGFloat, y: CGFloat)] = [
            ("xmark", L("action.close"), .close, 0, 0), ("text.viewfinder", L("selection.read"), .read, 1, 0),
            ("pencil.tip", L("thumbnail.edit"), .edit, 0, 1), ("pin", L("selection.pin"), .pin, 1, 1),
        ]
        for corner in corners where corner.action == .close || isRoomy { place(corner, in: controls) }
        if isMovie { place(("folder", L("thumbnail.reveal"), .reveal, 1, 0), in: controls) }
        controls.appearance = NSAppearance(named: .darkAqua)
        controls.alphaValue = 0
        addSubview(controls, positioned: .below, relativeTo: message)
        return controls
    }

    private var isMovie: Bool { thumbnail.movieSeconds != nil }

    /// Always there, because nothing else tells a movie from an image.
    private func showLength(_ seconds: Double) {
        let label = NSTextField.plain(size: 11, weight: .semibold, digits: true, color: .white)
        label.stringValue = RecordBar.text(seconds)
        let play = NSImageView(image: NSImage(systemSymbolName: "play.fill", accessibilityDescription: nil) ?? NSImage())
        play.symbolConfiguration = .init(pointSize: 8.5, weight: .bold)
        play.contentTintColor = .white
        let row = NSStackView(views: [play, label])
        row.spacing = 4
        let badge = GlassView(row, insets: NSEdgeInsets(top: 4, left: 8, bottom: 4, right: 9), cornerRadius: 11)
        badge.appearance = NSAppearance(named: .darkAqua)
        let size = badge.fittingSize
        badge.frame = CGRect(origin: CGPoint(x: ThumbnailLayout.shadow + 8, y: 0), size: size)
        addSubview(badge)
        length = badge
    }

    private func place(_ corner: (symbol: String, name: String, action: Action, x: CGFloat, y: CGFloat), in controls: NSView) {
        let side: CGFloat = 26, margin: CGFloat = 8
        let button = BarButton(.symbol(corner.symbol), label: corner.name, side: side) { [weak self] in self?.onAction?(corner.action) }
        button.toolTip = corner.name
        let glass = GlassView(button, insets: NSEdgeInsets(), cornerRadius: side / 2)
        glass.translatesAutoresizingMaskIntoConstraints = false
        controls.addSubview(glass)
        NSLayoutConstraint.activate([
            corner.x == 0 ? glass.leadingAnchor.constraint(equalTo: controls.leadingAnchor, constant: margin)
                : glass.trailingAnchor.constraint(equalTo: controls.trailingAnchor, constant: -margin),
            corner.y == 0 ? glass.topAnchor.constraint(equalTo: controls.topAnchor, constant: margin)
                : glass.bottomAnchor.constraint(equalTo: controls.bottomAnchor, constant: -margin),
        ])
    }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for layer in [shadowLayer, picture, haze, veil] { layer.frame = card }
        shadowLayer.shadowPath = CGPath(roundedRect: CGRect(origin: .zero, size: card.size), cornerWidth: 16, cornerHeight: 16, transform: nil)
        CATransaction.commit()
        controls?.frame = card
        length?.frame.origin.y = card.maxY - 8 - (length?.frame.height ?? 0)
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

    override func menu(for event: NSEvent) -> NSMenu? {
        stopTimer()
        let menu = NSMenu()
        menu.delegate = self
        let actions: [(Action, String, String)?] = [
            (.copy, L("action.copy"), "doc.on.doc"), isMovie ? (.edit, L("thumbnail.trim"), "scissors") : (.save, L("action.save"), "square.and.arrow.down"),
            (.share, L("thumbnail.share"), "square.and.arrow.up"), nil,
            thumbnail.capture == nil ? nil : (.edit, L("thumbnail.edit"), "pencil.tip"),
            thumbnail.capture == nil ? nil : (.pin, L("selection.pin"), "pin"),
            thumbnail.capture == nil ? nil : (.read, L("selection.read"), "text.viewfinder"), nil,
            (.open, L("thumbnail.open"), "eye"), (.reveal, L("thumbnail.reveal"), "folder"), nil, (.close, L("action.close"), "xmark"),
        ]
        for action in actions {
            guard let (action, name, symbol) = action else {
                if menu.items.last?.isSeparatorItem == false { menu.addItem(.separator()) }
                continue
            }
            menu.addItem(ThumbnailMenuItem(name, symbol) { [weak self] in self?.onAction?(action) })
        }
        return menu
    }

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
    @objc private func trimMovie() { onAction?(.edit) }

    /// Replaces the buttons with a short word.
    func confirm(_ text: String) {
        controls?.isHidden = true
        showHaze(true)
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
        haze.contents = nil
        onAction = nil
    }

    private func showHaze(_ isShown: Bool) {
        if isShown, haze.contents == nil { haze.contents = thumbnail.image.blurred(radius: 9)?.surface }
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.12)
        haze.opacity = isShown ? 1 : 0
        veil.opacity = isShown ? 1 : 0
        CATransaction.commit()
    }

    private func setControls(visible: Bool) {
        guard message.isHidden else { return }
        if controls == nil, visible { controls = buildControls() }
        guard let controls else { return }
        showHaze(visible)
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.12
            controls.animator().alphaValue = visible ? 1 : 0
        }
    }
}

extension ThumbnailView: NSMenuDelegate {
    func menuDidClose(_ menu: NSMenu) { startTimer() }
}

private final class ThumbnailMenuItem: NSMenuItem {
    private let perform: () -> Void

    init(_ title: String, _ symbol: String, perform: @escaping () -> Void) {
        self.perform = perform
        super.init(title: title, action: #selector(choose), keyEquivalent: "")
        target = self
        image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
    }

    @available(*, unavailable) required init(coder: NSCoder) { fatalError() }

    @objc private func choose() { perform() }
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
