import AppKit
import Canvas
import Export
import ScreenshotKit

/// One pinned image. Drag to move it, scroll to resize it, double-click to close it.
final class PinPanel: NSPanel {
    enum Action { case copy, save, read, translate, clickThrough, close, closeAll }

    var onAction: ((Action) -> Void)?
    /// Gets the text that was copied out of the picture.
    var onText: ((String) -> Void)?
    let content: ImageContent
    /// The bundle identifiers of those in the picture, the most important one first, and the name of that one.
    var apps: [String] = []
    var appName: String?
    private let picture: PinView
    private let original: CGSize
    private var zoom: CGFloat = 1
    /// Says what has become of it, once the keys rest.
    private let settled = LateAnnouncement()

    init(_ content: ImageContent) {
        self.content = content
        original = content.size
        let radius = content.isShaped ? 0 : OutputLook(cornerRadius: OutputLook.systemCornerRadius).cornerRadius(forContent: content.size)
        picture = PinView(content.picture, cornerRadius: radius)
        let frame = Desktop.flipped(CGRect(origin: content.origin, size: content.size))
        super.init(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = .floating
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        // A picture that brings a shadow of its own needs no other: the system would draw a line around all of it.
        hasShadow = !content.hasMargin
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        animationBehavior = .none
        // This app is never the active one.
        allowsToolTipsWhenApplicationIsInactive = true
        contentView = picture
        setAccessibilityLabel(L("pin.name"))
        picture.menuToShow = { [weak self] in self?.menu() }
        picture.describe = { [weak self] in self?.look }
    }

    override var canBecomeKey: Bool { true }

    func takeKeyboard() {
        makeKeyAndOrderFront(nil)
        picture.takeKeyboard()
    }

    override func resignKey() {
        super.resignKey()
        if picture.hasKeyboard { makeFirstResponder(nil) }
    }

    var isClickThrough = false {
        didSet {
            guard isClickThrough != oldValue else { return }
            ignoresMouseEvents = isClickThrough
            picture.isOutlined = isClickThrough
            Announcement.say(L(isClickThrough ? "access.on" : "access.off", L("pin.clickThrough")))
        }
    }

    /// How large it is and how much shines through it, for VoiceOver.
    private var look: String { L("access.pin.look", Int((zoom * 100).rounded()), Int((alphaValue * 100).rounded())) }

    // MARK: Text

    private var text: PictureTextView?
    var isReading: Bool { text != nil }

    func beginReading() {
        let text = PictureTextView(pixels: CGSize(width: content.region.width, height: content.region.height))
        text.frame = picture.bounds
        text.autoresizingMask = [.width, .height]
        text.onCopy = { [weak self] in self?.onText?($0) }
        text.isLit = true
        text.isWaiting = true
        picture.addSubview(text)
        self.text = text
        // The window server would move the window even where there is text.
        isMovableByWindowBackground = false
        picture.movesWindow = true
    }

    func show(_ found: PictureText) {
        text?.show(found)
        if isKeyWindow { makeFirstResponder(text) }
    }

    func endReading() {
        text?.removeFromSuperview()
        text = nil
        isMovableByWindowBackground = true
        picture.movesWindow = false
    }

    /// Lifts off the screen a little, so it is clear that this is no longer the window it was taken from.
    func appear() {
        orderFrontRegardless()
        guard !AccessOptions.current.isCalm else { return }
        let target = frame.offsetBy(dx: 0, dy: 6)
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.22
            context.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1)
            animator().setFrame(target, display: true)
        }
    }

    func disappear() {
        ignoresMouseEvents = true
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.14
            animator().alphaValue = 0
        } completionHandler: {
            MainActor.assumeIsolated {
                self.picture.release()
                self.contentView = nil
                self.close()
            }
        }
    }

    // MARK: Input

    override func scrollWheel(with event: NSEvent) {
        let amount = event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / 300 : event.scrollingDeltaY / 20
        guard amount != 0 else { return }
        if event.modifierFlags.contains(.option) {
            show(opacity: alphaValue + amount)
        } else {
            zoom(to: zoom * (1 + amount), around: NSEvent.mouseLocation)
        }
    }

    override func magnify(with event: NSEvent) { zoom(to: zoom * (1 + event.magnification), around: NSEvent.mouseLocation) }

    override func mouseUp(with event: NSEvent) { if event.clickCount == 2 { onAction?(.close) } }

    override func keyDown(with event: NSEvent) {
        let step: CGFloat = event.modifierFlags.contains(.shift) ? 10 : 1
        switch Int(event.keyCode) {
        case KeyCode.escape where text?.selectedText != nil: text?.clearSelection()
        case KeyCode.escape: if isReading { endReading() } else { onAction?(.close) }
        case KeyCode.left: setFrameOrigin(CGPoint(x: frame.minX - step, y: frame.minY))
        case KeyCode.right: setFrameOrigin(CGPoint(x: frame.minX + step, y: frame.minY))
        case KeyCode.up: setFrameOrigin(CGPoint(x: frame.minX, y: frame.minY + step))
        case KeyCode.down: setFrameOrigin(CGPoint(x: frame.minX, y: frame.minY - step))
        case KeyCode.tab: FloatingWindows.focusNext(event.modifierFlags.contains(.shift) ? -1 : 1)
        default:
            switch event.charactersIgnoringModifiers?.lowercased() {
            case "o": onAction?(.read)
            case "t": onAction?(.translate)
            default: super.keyDown(with: event)
            }
        }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.modifierFlags.contains(.command) else { return false }
        switch event.charactersIgnoringModifiers {
        case "c": if text?.selectedText != nil { text?.copy(nil) } else { onAction?(.copy) }
        case "a" where isReading: text?.selectAll(nil)
        case "s": onAction?(.save)
        case "w": onAction?(.close)
        case "0": reset()
        case "+", "=": zoomIn()
        case "-": zoomOut()
        default: return false
        }
        return true
    }

    private func show(opacity: CGFloat) { alphaValue = opacity.clamped(0.2, 1) }

    @objc private func zoomIn() { zoom(by: 1.25) }
    @objc private func zoomOut() { zoom(by: 0.8) }

    private func zoom(by factor: CGFloat) {
        zoom(to: zoom * factor, around: CGPoint(x: frame.midX, y: frame.midY))
        settled.say { [weak self] in self?.look }
    }

    /// Keeps the point under the pointer where it is.
    private func zoom(to wanted: CGFloat, around point: CGPoint) {
        let smallest = min(1, 48 / max(min(original.width, original.height), 1))
        let next = wanted.clamped(smallest, 6), factor = next / zoom
        guard abs(factor - 1) > 0.0005 else { return }
        zoom = next
        let anchor = frame.contains(point) ? point : CGPoint(x: frame.midX, y: frame.midY)
        setFrame(
            CGRect(
                x: anchor.x - (anchor.x - frame.minX) * factor, y: anchor.y - (anchor.y - frame.minY) * factor, width: original.width * next,
                height: original.height * next),
            display: true)
        picture.zoom = next
        invalidateShadow()
    }

    // MARK: Menu

    private func menu() -> NSMenu {
        let menu = NSMenu()
        add(L("action.copy"), "doc.on.doc", "c", #selector(copyImage), to: menu)
        add(L("action.save"), "square.and.arrow.down", "s", #selector(saveImage), to: menu)
        menu.addItem(.separator())
        let reading = add(L("menu.text"), "text.viewfinder", "o", #selector(readImage), to: menu)
        reading.keyEquivalentModifierMask = []
        reading.state = isReading ? .on : .off
        add(L("selection.translate"), "translate", "t", #selector(translateImage), to: menu).keyEquivalentModifierMask = []
        menu.addItem(.separator())
        add(L("editor.zoom.in"), "plus.magnifyingglass", "+", #selector(zoomIn), to: menu)
        add(L("editor.zoom.out"), "minus.magnifyingglass", "-", #selector(zoomOut), to: menu)
        add(L("pin.reset"), "1.magnifyingglass", "0", #selector(reset), to: menu)
        menu.addItem(opacities())
        add(L("pin.clickThrough"), "cursorarrow.rays", "", #selector(letClicksThrough), to: menu).state = isClickThrough ? .on : .off
        menu.addItem(.separator())
        add(L("pin.close"), "xmark", "w", #selector(closePin), to: menu)
        add(L("pin.closeAll"), "xmark.square", "", #selector(closeAllPins), to: menu)
        return menu
    }

    /// The wheel finds everything in between.
    private func opacities() -> NSMenuItem {
        let item = NSMenuItem(title: L("access.pin.opacity"), action: nil, keyEquivalent: ""), menu = NSMenu()
        item.image = NSImage(systemSymbolName: "circle.lefthalf.filled", accessibilityDescription: nil)
        for percent in [100, 80, 60, 40, 20] {
            let isOn = abs(alphaValue * 100 - CGFloat(percent)) < 1
            menu.addItem(NSMenuItem("\(percent)%", isOn: isOn) { [weak self] in self?.show(opacity: CGFloat(percent) / 100) })
        }
        item.submenu = menu
        return item
    }

    @discardableResult
    private func add(_ title: String, _ symbol: String, _ key: String, _ action: Selector, to menu: NSMenu) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        item.target = self
        item.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
        menu.addItem(item)
        return item
    }

    @objc private func readImage() { onAction?(.read) }
    @objc private func translateImage() { onAction?(.translate) }
    @objc private func copyImage() { onAction?(.copy) }
    @objc private func saveImage() { onAction?(.save) }
    @objc private func letClicksThrough() { onAction?(.clickThrough) }
    @objc private func closePin() { onAction?(.close) }
    @objc private func closeAllPins() { onAction?(.closeAll) }

    @objc private func reset() {
        alphaValue = 1
        zoom(to: 1, around: CGPoint(x: frame.midX, y: frame.midY))
    }
}

/// Shows the pixels straight from shared memory, with round corners.
private final class PinView: NSView {
    private let dashes = CAShapeLayer()
    private let cornerRadius: CGFloat

    init(_ picture: Bitmap, cornerRadius: CGFloat) {
        self.cornerRadius = cornerRadius
        super.init(frame: CGRect(origin: .zero, size: CGSize(width: 10, height: 10)))
        let layer = CALayer()
        self.layer = layer
        wantsLayer = true
        layer.contents = picture.surface
        layer.contentsGravity = .resize
        layer.cornerRadius = cornerRadius
        layer.cornerCurve = .continuous
        layer.masksToBounds = true
        dashes.fillColor = nil
        dashes.strokeColor = NSColor.controlAccentColor.cgColor
        dashes.lineWidth = 2
        dashes.lineDashPattern = [6, 4]
        dashes.isHidden = true
        layer.addSublayer(dashes)
        toolTip = L("pin.help")
        setAccessibilityElement(true)
        setAccessibilityLabel(L("pin.name"))
        setAccessibilityHelp(L("access.pin.help"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isFlipped: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    // MARK: Without a mouse

    var menuToShow: () -> NSMenu? = { nil }
    var describe: () -> String? = { nil }
    /// A click must not put a ring around it.
    private var isInvited = false

    var hasKeyboard: Bool { window?.firstResponder === self }

    func takeKeyboard() {
        isInvited = true
        defer { isInvited = false }
        window?.makeFirstResponder(self)
    }

    override var acceptsFirstResponder: Bool { isInvited }
    override var focusRingMaskBounds: NSRect { bounds }

    override func drawFocusRingMask() {
        NSBezierPath(roundedRect: bounds, xRadius: cornerRadius * zoom, yRadius: cornerRadius * zoom).fill()
    }

    override func menu(for event: NSEvent) -> NSMenu? { menuToShow() }

    /// While its text can be selected, there is something in it to be found.
    override func accessibilityRole() -> NSAccessibility.Role? { movesWindow ? .group : .image }
    override func accessibilityValue() -> Any? { describe() }
    override func accessibilityCustomActions() -> [NSAccessibilityCustomAction]? { menuToShow()?.spokenActions }

    /// Whether this view has to move the window, because the window server does not.
    var movesWindow = false
    private var press: NSEvent?

    override func mouseDown(with event: NSEvent) {
        subviews.lazy.compactMap { $0 as? PictureTextView }.first?.clearSelection()
        press = event
        super.mouseDown(with: event)
    }

    override func mouseDragged(with event: NSEvent) {
        guard movesWindow, let press else { return super.mouseDragged(with: event) }
        self.press = nil
        window?.performDrag(with: press)
    }

    var zoom: CGFloat = 1 { didSet { needsLayout = true } }
    var isOutlined = false { didSet { dashes.isHidden = !isOutlined } }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer?.cornerRadius = cornerRadius * zoom
        dashes.frame = bounds
        dashes.path = CGPath(
            roundedRect: bounds.insetBy(dx: 1, dy: 1), cornerWidth: cornerRadius * zoom, cornerHeight: cornerRadius * zoom, transform: nil)
        CATransaction.commit()
    }

    func release() { layer?.contents = nil }
}
