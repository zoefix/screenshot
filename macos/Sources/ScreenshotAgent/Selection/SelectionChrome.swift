import AppKit
import Canvas
import ScreenshotKit

/// Everything that floats around the selection: loupe, size, tools and hints.
final class SelectionChrome {
    let bar: SelectionBar
    let badge = SizeBadge()
    let options = MarkOptionsBar()
    private let loupe = Loupe()
    private var note: NSView?
    private var ruler: Ruler?
    private let hints: KeyHints
    private var caption: KeyHints?
    private var message: KeyHints?
    private var sheet: KeySheet?
    private let showsHints: Bool
    /// The tools are above the area, and everything that belongs to them is above them.
    private var isAbove = false

    /// The options, and a little air above them.
    private static let extra = MarkOptionsBar.height + 6

    init(actions: [SelectionBar.Action], showsHints: Bool) {
        bar = SelectionBar(actions: actions)
        self.showsHints = showsHints
        let named: [SelectionBar.Action] = [.copy, .save, .read, .translate, .pin, .cancel]
        hints = KeyHints(named.filter { $0 == .copy || actions.contains($0) }.map { ($0.key, $0.name) } + [("?", L("keys.all"))])
        bar.onDescribe = { [weak self] in self?.describe($0) }
        options.onDescribe = { [weak self] in self?.describe($0.map { ("", $0) }) }
        badge.onDescribe = { [weak self] in self?.describe($0) }
    }

    // MARK: Loupe

    /// Returns the text of the color under the pointer.
    func showLoupe(_ frame: Frame, at point: CGPoint, in view: SelectionView, notation: ColorFormat) -> String? {
        let pixel = frame.display.pixel(at: point)
        let position = CGPoint(x: point.x - view.display.frame.minX, y: point.y - view.display.frame.minY)
        move(loupe, into: view)
        withoutAnimation { loupe.frame.origin = Placement.loupe(size: Loupe.size, at: position, in: view.bounds) }
        return withoutAnimation { loupe.show(frame, x: pixel.x, y: pixel.y, notation: notation) }
    }

    func hideLoupe() { loupe.removeFromSuperview() }

    // MARK: Purpose

    /// Says next to the pointer what the area is for when that is not an image.
    func showNote(_ symbol: String, _ text: String, at point: CGPoint, in view: SelectionView) {
        let note = note ?? Self.note(symbol, text)
        self.note = note
        let position = CGPoint(x: point.x - view.display.frame.minX, y: point.y - view.display.frame.minY)
        move(note, into: view)
        withoutAnimation { note.frame.origin = Placement.loupe(size: note.frame.size, at: position, in: view.bounds, distance: 14) }
    }

    func hideNote() {
        note?.removeFromSuperview()
        note = nil
    }

    private static func note(_ symbol: String, _ text: String) -> NSView {
        let icon = NSImageView(image: NSImage(systemSymbolName: symbol, accessibilityDescription: nil) ?? NSImage())
        icon.symbolConfiguration = .init(pointSize: 12.5, weight: .semibold)
        icon.contentTintColor = .white
        icon.setAccessibilityElement(false)
        let label = NSTextField.plain(size: 12, weight: .medium, color: .white)
        label.stringValue = text
        let row = NSStackView(views: [icon, label])
        row.spacing = 6
        let glass = GlassView(row, insets: NSEdgeInsets(top: 6, left: 10, bottom: 6, right: 12), cornerRadius: 14, isDark: true)
        glass.frame.size = glass.fittingSize
        return glass
    }

    // MARK: Ruler

    func showRuler(_ frame: Frame, at point: CGPoint, in view: SelectionView) -> CGSize? {
        let ruler = ruler ?? Ruler()
        self.ruler = ruler
        move(ruler, into: view)
        ruler.frame = view.bounds
        return ruler.measure(frame, at: point)
    }

    func hideRuler() {
        ruler?.removeFromSuperview()
        ruler = nil
    }

    // MARK: Keys

    func showKeys(in view: SelectionView) {
        guard sheet == nil else { return }
        let sheet = KeySheet()
        self.sheet = sheet
        view.addSubview(sheet)
        Announcement.say(sheet.spokenText)
        let size = sheet.fittingSize, area = view.usableBounds
        sheet.frame = CGRect(origin: CGPoint(x: (area.midX - size.width / 2).rounded(), y: (area.midY - size.height / 2).rounded()), size: size)
        sheet.alphaValue = 0
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.12
            sheet.animator().alphaValue = 1
        }
    }

    func hideKeys() {
        sheet?.removeFromSuperview()
        sheet = nil
    }

    // MARK: Size

    func showSize(_ pixels: CGSize, style: String?, around area: CGRect, in view: SelectionView) {
        badge.show(pixels, style: style)
        let size = badge.fittingSize
        move(badge, into: view)
        badge.frame = CGRect(origin: Placement.badge(size: size, around: area, in: view.usableBounds), size: size)
    }

    func hideSize() { badge.removeFromSuperview() }

    // MARK: Tools

    func showBar(around area: CGRect, in view: SelectionView, marks: MarkController?, isPickingColor: Bool) {
        bar.show(marks, isPickingColor: isPickingColor)
        let size = bar.fittingSize, isNew = bar.superview !== view
        move(bar, into: view)
        let origin = Placement.toolbar(
            size: size, extra: Self.extra, around: area, badge: badge.superview === view ? badge.frame : .null, in: view.usableBounds)
        bar.frame = CGRect(origin: origin, size: size)
        isAbove = bar.frame.maxY <= area.minY
        showOptions(marks, isBelow: origin.y >= area.maxY, in: view)
        placeCaption(in: view)
        guard isNew else { return }
        bar.alphaValue = 0
        if !AccessOptions.current.isCalm { bar.frame.origin.y = origin.y + 6 }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.22
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            bar.animator().alphaValue = 1
            bar.animator().frame.origin = origin
        }
    }

    func hideBar() { [bar, options, caption, message, hints].forEach { $0?.removeFromSuperview() } }

    /// Says something until the marks change, with a key when the message is about the next press of it.
    func say(_ message: String, key: String = "") {
        self.message?.removeFromSuperview()
        self.message = KeyHints([(key, message)])
        if let view = bar.superview as? SelectionView { placeCaption(in: view) }
        Announcement.say(message)
    }

    func dropMessage() {
        message?.removeFromSuperview()
        message = nil
    }

    // MARK: Keyboard

    /// What the keyboard can go to besides the area, one bar after the other.
    private var bars: [[GlassButton]] {
        [options.superview == nil ? [] : options.buttons, bar.superview == nil ? [] : bar.buttons].filter { !$0.isEmpty }
    }

    private var place: (bar: Int, button: Int)? {
        for (index, buttons) in bars.enumerated() {
            if let button = buttons.firstIndex(where: { $0.hasKeyboard }) { return (index, button) }
        }
        return nil
    }

    /// The keyboard is with one of the buttons.
    var hasKeyboard: Bool { place != nil }

    /// Goes on to the next bar or back to the one before. Returns false behind the last one.
    func walk(_ step: Int) -> Bool {
        let bars = bars, next = place.map { $0.bar + step } ?? (step > 0 ? 0 : bars.count - 1)
        guard bars.indices.contains(next) else { return false }
        let buttons = bars[next].filter(\.isEnabled)
        return (buttons.first { ($0 as? BarButton)?.isChosen == true } ?? buttons.first)?.takeKeyboard() ?? false
    }

    /// From one button to the next.
    func move(_ step: Int) { if let place { bars[place.bar].moveKeyboard(step) } }

    func press() {
        guard let place else { return }
        bars[place.bar][place.button].performClick(nil)
    }

    func contains(_ point: CGPoint, in view: SelectionView) -> Bool {
        [bar, options, badge].contains { $0.superview === view && $0.frame.insetBy(dx: -4, dy: -4).contains(point) }
    }

    func release() {
        loupe.release()
        hideNote()
        hideRuler()
        hideKeys()
        hideBar()
        [loupe, badge].forEach { $0.removeFromSuperview() }
    }

    private func showOptions(_ marks: MarkController?, isBelow: Bool, in view: SelectionView) {
        guard let marks, marks.styledTool != nil else { return options.removeFromSuperview() }
        options.show(marks)
        move(options, into: view)
        let size = options.fittingSize, limits = view.usableBounds.insetBy(dx: Placement.margin, dy: 0)
        let x = (bar.frame.midX - size.width / 2).clamped(limits.minX, limits.maxX - size.width)
        options.frame = CGRect(
            x: x.rounded(), y: isBelow ? bar.frame.maxY + 6 : bar.frame.minY - 6 - size.height, width: size.width, height: size.height)
    }

    /// The line next to the tools names what is under the pointer, and otherwise the keys while they are new.
    private func describe(_ button: (key: String, label: String)?) {
        caption?.removeFromSuperview()
        caption = button.map { KeyHints([$0]) }
        if let view = bar.superview as? SelectionView { placeCaption(in: view) }
    }

    private func placeCaption(in view: SelectionView) {
        let hasOptions = options.superview != nil
        let line = caption ?? message ?? (showsHints && !hasOptions ? hints : nil)
        for other in [caption, message, hints] where other !== line { other?.removeFromSuperview() }
        guard let line else { return }
        move(line, into: view)
        let size = line.fittingSize, tools = hasOptions ? bar.frame.union(options.frame) : bar.frame
        let below = tools.maxY + 12, above = tools.minY - 12 - size.height
        let hasRoom = isAbove ? above >= view.usableBounds.minY + 6 : below + size.height > view.bounds.maxY - 6
        let y = hasRoom ? above : below
        let limits = view.usableBounds.insetBy(dx: Placement.margin, dy: 0)
        let x = (bar.frame.midX - size.width / 2).clamped(limits.minX, limits.maxX - size.width)
        line.frame = CGRect(x: x.rounded(), y: y, width: size.width, height: size.height)
    }

    private func move(_ item: NSView, into view: SelectionView) {
        if item.superview !== view { view.addSubview(item) }
    }

    private func withoutAnimation<Result>(_ body: () -> Result) -> Result {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        return body()
    }
}

extension SelectionView {
    /// The part of the display that no camera housing covers.
    var usableBounds: CGRect {
        guard let insets = window?.screen?.safeAreaInsets else { return bounds }
        return CGRect(x: insets.left, y: insets.top, width: bounds.width - insets.left - insets.right, height: bounds.height - insets.top - insets.bottom)
    }
}
