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
    private(set) var content: PictureText?
    private var links: [WebLinks.Link] = []
    private(set) var stops: [TextStop] = []
    /// Where Tab goes on from. Only a code is chosen by this alone.
    private var stop: Int?

    private var selection: Range<Int>? { didSet { if selection != oldValue { showSelection() } } }
    /// Whether the keyboard moves the beginning of the selection instead of its end.
    private var movesStart = false
    private let settled = LateAnnouncement()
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
        stops = content.map(TextStop.all) ?? []
        clearSelection()
        isWaiting = false
        veil.show(content.map { $0.lineAreas + $0.codes.map(\.area) } ?? [], of: pixels)
        veil.isLit = isLit && content != nil
        setAccessibilityElement(!stops.isEmpty)
        setAccessibilityValue(content.map { ([$0.text] + $0.codes.map(\.text)).filter { !$0.isEmpty }.joined(separator: "\n") })
        setAccessibilityCustomActions(stops.filter { $0.url != nil || $0.range == nil }.flatMap(actions(for:)))
        needsLayout = true
    }

    /// A link or a code is nothing that VoiceOver could press.
    private func actions(for stop: TextStop) -> [NSAccessibilityCustomAction] {
        let copy = NSAccessibilityCustomAction(name: L("action.copy") + " " + stop.title) { [weak self] in
            self?.deliver(stop.text)
            return true
        }
        guard let url = stop.url else { return [copy] }
        return [NSAccessibilityCustomAction(name: L("read.open") + " " + stop.title) { NSWorkspace.shared.open(url) }, copy]
    }

    public var hasContent: Bool { content != nil }
    public var hasText: Bool { content?.isEmpty == false }
    public var selectedText: String? { chosenCode?.text ?? selection.flatMap { range in range.isEmpty ? nil : content?[range] } }
    private var chosenCode: TextStop? { stop.flatMap { stops[$0].range == nil ? stops[$0] : nil } }

    public func clearSelection() {
        stop = nil
        selection = nil
        showSelection()
    }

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
        marker.strokeColor = AccessOptions.current.isContrasting ? NSColor.controlAccentColor.cgColor : nil
        for area in chosenCode.map({ [$0.area] }) ?? selection.flatMap({ content?.areas(of: $0) }) ?? [] {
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
        stop = nil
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
            NSMenu.popUpContextMenu(offer(TextStop(text: code.text, url: WebLinks.url(of: code.text))), with: event, for: self)
        } else if let link = link(at: point), let text = content?[link.range] {
            selection = link.range
            NSMenu.popUpContextMenu(offer(TextStop(text: text, url: link.url)), with: event, for: self)
        }
    }

    private func select(to place: Int) {
        let end = range(of: unit, at: place)
        let all = min(anchor.lowerBound, end.lowerBound)..<max(anchor.upperBound, end.upperBound)
        movesStart = place < anchor.lowerBound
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
        select(content.range)
    }

    private func select(_ range: Range<Int>?) {
        dim(false)
        stop = nil
        movesStart = false
        selection = range
        showSelection()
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

    // MARK: Menus

    /// For an address or a code.
    private func offer(_ stop: TextStop) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        menu.addItem(NSMenuItem(stop.title, isEnabled: false) {})
        menu.addItem(.separator())
        if let url = stop.url { menu.addItem(NSMenuItem(L("read.open"), symbol: "safari") { NSWorkspace.shared.open(url) }) }
        menu.addItem(NSMenuItem(L("action.copy"), symbol: "doc.on.doc") { [weak self] in self?.deliver(stop.text) })
        return menu
    }

    private func menu(about text: String) -> NSMenu {
        let menu = NSMenu(), corner = corner
        menu.addItem(NSMenuItem(L("action.copy"), symbol: "doc.on.doc") { [weak self] in self?.deliver(text) })
        menu.addItem(NSMenuItem(L("read.selectAll"), symbol: "text.line.first.and.arrowtriangle.forward") { [weak self] in self?.selectAll(nil) })
        menu.addItem(.separator())
        menu.addItem(NSMenuItem(L("read.lookUp"), symbol: "character.book.closed") { [weak self] in
            self?.showDefinition(for: NSAttributedString(string: text), at: corner)
        })
        return menu
    }

    /// Below the beginning of what is selected.
    private var corner: CGPoint {
        let area = chosenCode?.area ?? content?.areas(of: selection ?? 0..<0).first
        return area.map { CGPoint(x: $0.minX * scale, y: $0.maxY * scale) } ?? .zero
    }

    public override func menu(for event: NSEvent) -> NSMenu? {
        let point = pixel(event)
        guard let content, content.code(at: point) == nil, let place = content.place(closestTo: point) else { return nil }
        if selection?.contains(place) != true { select(range(of: .word, at: place)) }
        return selectedText.map { menu(about: $0) }
    }

    /// From the keyboard or from VoiceOver, without a pointer that would say what is meant.
    public override func showContextMenuForSelection(_ sender: Any?) {
        guard let text = selectedText else {
            nextResponder?.tryToPerform(#selector(showContextMenuForSelection(_:)), with: sender)
            return
        }
        let chosen = stop.map { stops[$0] }, isAddress = chosen?.text == text && (chosen?.url != nil || chosen?.range == nil)
        let menu = isAddress ? chosen.map(offer) : nil
        (menu ?? self.menu(about: text)).popUp(positioning: nil, at: corner, in: self)
    }

    // MARK: Keyboard

    public override func keyDown(with event: NSEvent) { if !handleKey(event) { super.keyDown(with: event) } }

    /// Tab goes from one paragraph, address and code to the next, and Shift with an arrow takes in more or less. Returns false when the
    /// key means nothing here.
    func handleKey(_ event: NSEvent) -> Bool {
        let flags = event.modifierFlags, isExtending = flags.contains(.shift) && selection != nil
        guard flags.isDisjoint(with: [.command, .control]) else { return false }
        switch event.keyCode {
        case 36, 76:
            guard selectedText != nil else { return false }
            showContextMenuForSelection(self)
        case 48: return walk(flags.contains(.shift) ? -1 : 1)
        case 123 where isExtending: extend(isForward: false, byWord: flags.contains(.option))
        case 124 where isExtending: extend(isForward: true, byWord: flags.contains(.option))
        default: return false
        }
        return true
    }

    private func walk(_ step: Int) -> Bool {
        let next = stop.map { $0 + step } ?? (step > 0 ? 0 : stops.count - 1)
        guard stops.indices.contains(next) else { return false }
        select(stops[next].range)
        stop = next
        showSelection()
        Announcement.say(stops[next].text)
        return true
    }

    private func extend(isForward: Bool, byWord: Bool) {
        guard let content, let selection else { return }
        let text = content.text as NSString, all = 0..<text.length
        let moving = movesStart ? selection.lowerBound : selection.upperBound, fixed = movesStart ? selection.upperBound : selection.lowerBound
        guard isForward ? moving < all.upperBound : moving > all.lowerBound else { return }
        let letter = text.rangeOfComposedCharacterSequence(at: isForward ? moving : moving - 1)
        let next = byWord ? NSAttributedString(string: content.text).nextWord(from: moving, forward: isForward)
            : isForward ? NSMaxRange(letter) : letter.location
        // Something is always selected, or the next key would have nothing to go on from.
        guard next != fixed, (0...all.upperBound).contains(next) else { return }
        movesStart = next < fixed
        self.selection = min(next, fixed)..<max(next, fixed)
        settled.say { [weak self] in self?.selectedText }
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
