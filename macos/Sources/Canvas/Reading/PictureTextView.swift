import AppKit
import QuartzCore
import ScreenshotKit

/// Lies over a picture and makes the text in it selectable, the way it is on a page. Wherever there is no text, the
/// pointer gets through to what is below.
public final class PictureTextView: NSView {
    /// Gets what the user has copied. Without it the text goes to the clipboard and nothing else happens.
    public var onCopy: ((String) -> Void)?
    /// Called when the picture gets its light back because somebody has begun to select.
    public var onUnlit: (() -> Void)?

    private let pixels: CGSize
    private let veil = PictureVeil()
    private let marker = CAShapeLayer()
    private var content: PictureText?
    private var links: [WebLinks.Link] = []

    private var selection: Range<Int>? { didSet { if selection != oldValue { showSelection() } } }
    /// What the press has selected. Dragging goes on from there, in units of the same kind.
    private var anchor = 0..<0
    private var unit = Unit.letter
    private var hasMoved = false

    private enum Unit { case letter, word, paragraph }

    /// `pixels` is the size of the picture that was read. The view may have any other one.
    public init(pixels: CGSize) {
        self.pixels = pixels
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        layer?.addSublayer(veil)
        layer?.addSublayer(marker)
        marker.fillColor = NSColor.controlAccentColor.withAlphaComponent(0.36).cgColor
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .cursorUpdate, .activeAlways, .inVisibleRect], owner: self))
        setAccessibilityElement(false)
        setAccessibilityRole(.staticText)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    public override var isFlipped: Bool { true }
    public override var acceptsFirstResponder: Bool { content != nil }
    public override var mouseDownCanMoveWindow: Bool { false }
    public override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    // MARK: Content

    /// That of the picture, in points of this view.
    public var cornerRadius: CGFloat = 0 { didSet { veil.cornerRadius = cornerRadius } }

    /// Shows that the picture is being read.
    public var isWaiting = false { didSet { veil.isWaiting = isWaiting } }

    /// Darkens everything but the text, until somebody selects some of it.
    public var isLit = false { didSet { veil.isLit = isLit && content != nil } }

    public func show(_ content: PictureText?) {
        self.content = content
        links = content.map { WebLinks.links(in: $0.text) } ?? []
        selection = nil
        isWaiting = false
        veil.show(content.map { $0.lineAreas + $0.codes.map(\.area) } ?? [], of: pixels)
        veil.isLit = isLit && content != nil
        setAccessibilityElement(content?.isEmpty == false)
        setAccessibilityValue(content?.text)
        needsLayout = true
    }

    public var hasContent: Bool { content != nil }
    public var hasText: Bool { content?.isEmpty == false }
    public var selectedText: String? { selection.flatMap { range in range.isEmpty ? nil : content?[range] } }

    public func clearSelection() { selection = nil }

    public override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        veil.frame = bounds
        marker.frame = bounds
        CATransaction.commit()
        showSelection()
    }

    private var scale: CGFloat { bounds.width / max(pixels.width, 1) }

    private func showSelection() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let path = CGMutablePath(), scale = scale
        for area in selection.flatMap({ content?.areas(of: $0) }) ?? [] {
            let shape = area.applying(CGAffineTransform(scaleX: scale, y: scale)).insetBy(dx: -1, dy: -1)
            path.addRoundedRect(in: shape, cornerWidth: min(3, shape.width / 2), cornerHeight: min(3, shape.height / 2))
        }
        marker.path = path
        CATransaction.commit()
        guard hasText else { return }
        setAccessibilitySelectedText(selectedText)
    }

    // MARK: Pointer

    private func pixel(_ event: NSEvent) -> CGPoint {
        let point = convert(event.locationInWindow, from: nil)
        return CGPoint(x: point.x / max(scale, 0.0001), y: point.y / max(scale, 0.0001))
    }

    private func isUseful(_ point: CGPoint) -> Bool { content?.hasText(at: point) == true || content?.code(at: point) != nil }

    /// Text and codes are for this view, everything else is for the picture.
    public override func hitTest(_ point: NSPoint) -> NSView? {
        guard let superview, !isHidden, content != nil else { return nil }
        let own = convert(point, from: superview)
        return isUseful(CGPoint(x: own.x / max(scale, 0.0001), y: own.y / max(scale, 0.0001))) ? self : nil
    }

    public override func mouseMoved(with event: NSEvent) { updateCursor(event) }
    public override func mouseEntered(with event: NSEvent) { updateCursor(event) }
    public override func cursorUpdate(with event: NSEvent) { updateCursor(event) }

    private func updateCursor(_ event: NSEvent) {
        let point = pixel(event)
        guard isUseful(point) else { return NSCursor.arrow.set() }
        let isTarget = content?.code(at: point) != nil || link(at: point) != nil
        (isTarget ? NSCursor.pointingHand : .iBeam).set()
    }

    private func link(at point: CGPoint) -> WebLinks.Link? {
        links.first { link in content?.areas(of: link.range).contains { $0.contains(point) } == true }
    }

    public override func mouseDown(with event: NSEvent) {
        let point = pixel(event)
        window?.makeFirstResponder(self)
        hasMoved = false
        guard let content, content.code(at: point) == nil, let place = content.place(closestTo: point) else { return }
        dim(false)
        if event.modifierFlags.contains(.shift), let selection {
            let isBefore = abs(place - selection.lowerBound) < abs(place - selection.upperBound)
            anchor = isBefore ? selection.upperBound..<selection.upperBound : selection.lowerBound..<selection.lowerBound
            unit = .letter
        } else {
            unit = event.clickCount == 1 ? .letter : event.clickCount == 2 ? .word : .paragraph
            anchor = range(of: unit, at: place)
        }
        select(to: place)
    }

    public override func mouseDragged(with event: NSEvent) {
        guard let place = content?.place(closestTo: pixel(event)) else { return }
        hasMoved = true
        autoscroll(with: event)
        select(to: place)
    }

    /// A click on an address or a code, and not one that has selected something.
    public override func mouseUp(with event: NSEvent) {
        let point = pixel(event)
        guard !hasMoved, event.clickCount == 1, !event.modifierFlags.contains(.shift) else { return }
        if let code = content?.code(at: point) {
            offer(code.text, WebLinks.url(of: code.text), event)
        } else if let link = link(at: point), let text = content?[link.range] {
            selection = link.range
            offer(text, link.url, event)
        }
    }

    private func select(to place: Int) {
        let end = range(of: unit, at: place)
        let all = min(anchor.lowerBound, end.lowerBound)..<max(anchor.upperBound, end.upperBound)
        selection = all.isEmpty ? nil : all
    }

    private func range(of unit: Unit, at place: Int) -> Range<Int> {
        guard let content, unit != .letter, let paragraph = content.paragraph(at: place), !paragraph.isEmpty else { return place..<place }
        guard unit == .word else { return paragraph }
        // The system also knows where the words of Chinese and Japanese end.
        let text = NSAttributedString(string: content[paragraph]), index = min(place - paragraph.lowerBound, text.length - 1)
        let word = text.doubleClick(at: max(0, index))
        return paragraph.lowerBound + word.location..<paragraph.lowerBound + NSMaxRange(word)
    }

    // MARK: Actions

    /// What is selected, or else what whoever has the keyboard next makes of it.
    @objc public func copy(_ sender: Any?) {
        if let text = selectedText { deliver(text) } else { nextResponder?.tryToPerform(#selector(copy(_:)), with: sender) }
    }

    @objc public override func selectAll(_ sender: Any?) {
        guard let content, !content.isEmpty else { return }
        dim(false)
        selection = content.range
    }

    private func dim(_ isDark: Bool) {
        guard isLit != isDark else { return }
        isLit = isDark
        if !isDark { onUnlit?() }
    }

    private func deliver(_ text: String) {
        if let onCopy { return onCopy(text) }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    private func offer(_ text: String, _ url: URL?, _ event: NSEvent) {
        let menu = NSMenu()
        menu.autoenablesItems = false
        let title = text.count > 60 ? text.prefix(40) + "…" + text.suffix(18) : text[...]
        menu.addItem(NSMenuItem(String(title), isEnabled: false) {})
        menu.addItem(.separator())
        if let url { menu.addItem(NSMenuItem(L("read.open"), symbol: "safari") { NSWorkspace.shared.open(url) }) }
        menu.addItem(NSMenuItem(L("action.copy"), symbol: "doc.on.doc") { [weak self] in self?.deliver(text) })
        NSMenu.popUpContextMenu(menu, with: event, for: self)
    }

    public override func menu(for event: NSEvent) -> NSMenu? {
        let point = pixel(event)
        guard let content, content.code(at: point) == nil, let place = content.place(closestTo: point) else { return nil }
        if selection?.contains(place) != true { selection = range(of: .word, at: place) }
        guard let text = selectedText else { return nil }
        let menu = NSMenu()
        menu.addItem(NSMenuItem(L("action.copy"), symbol: "doc.on.doc") { [weak self] in self?.deliver(text) })
        menu.addItem(NSMenuItem(L("read.selectAll"), symbol: "text.line.first.and.arrowtriangle.forward") { [weak self] in self?.selectAll(nil) })
        menu.addItem(.separator())
        let corner = content.areas(of: selection ?? 0..<0).first.map { CGPoint(x: $0.minX * scale, y: $0.maxY * scale) } ?? .zero
        menu.addItem(NSMenuItem(L("read.lookUp"), symbol: "character.book.closed") { [weak self] in
            self?.showDefinition(for: NSAttributedString(string: text), at: corner)
        })
        return menu
    }
}

extension PictureTextView: NSMenuItemValidation {
    public func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(selectAll(_:)): hasText
        default: true
        }
    }
}
