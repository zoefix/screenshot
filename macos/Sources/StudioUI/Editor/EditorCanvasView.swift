import AppKit
import Canvas
import Export
import ScreenshotCore
import ScreenshotKit

/// Shows the image the way it will be finished, and turns events into changes of the marks or of the crop.
final class EditorCanvasView: NSView {
    /// Room around the image: below it float the tools.
    private static let margins = NSEdgeInsets(top: 36, left: 44, bottom: 132, right: 44)
    private static let zoomLimits: ClosedRange<CGFloat> = 0.05...8

    var look = OutputLook()

    private let model: EditorModel
    private let surround = EditorSurround()
    private let cropping = CropOverlay()
    private var text: PictureTextView?
    private lazy var host = MarkHost(view: self, controller: model.controller) { content, decoration in
        layer?.addSublayer(content)
        layer?.addSublayer(decoration)
    }
    /// Where the part of the image that is shown lies in this view.
    private var place = CGRect.zero
    private var shown = CGRect.zero
    private var radius: CGFloat = 0

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    init(_ model: EditorModel) {
        self.model = model
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        surround.install(in: layer!)
        _ = host
        layer?.addSublayer(cropping)
        model.controller.onType = { [weak self] in self?.host.type($0) }
        model.controller.onInterrupt = { [weak self] in self?.host.endTyping() }
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .cursorUpdate, .activeInKeyWindow, .inVisibleRect], owner: self))
        setAccessibilityElement(true)
        setAccessibilityRole(.layoutArea)
        setAccessibilityLabel(L("editor.canvas"))
        setAccessibilityHelp(L("access.draw.help"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        window?.makeFirstResponder(self)
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        arrange()
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        arrange()
    }

    func release() {
        host.endTyping()
        host.release()
        surround.release()
    }

    // MARK: Layout

    var isFitted: Bool { model.zoom == nil }

    func arrange(isSettled: Bool = true) {
        guard let picture = model.picture, let room = enclosingScrollView?.contentSize, room.width > 0 else { return }
        let isCropping = model.crop != nil, area = isCropping ? model.fullArea : model.area
        let look = isCropping ? OutputLook() : look, padding = look.padding(around: area.size, scale: model.scale), margins = Self.margins
        let total = CGSize(width: area.width + padding.left + padding.right, height: area.height + padding.top + padding.bottom)
        let fitting = min(
            (room.width - margins.left - margins.right) / total.width, (room.height - margins.top - margins.bottom) / total.height, 1)
        let zoom = (model.zoom ?? fitting).clamped(to: Self.zoomLimits)
        let size = CGSize(
            width: max(room.width, total.width * zoom + margins.left + margins.right),
            height: max(room.height, total.height * zoom + margins.top + margins.bottom))
        if frame.size != size { setFrameSize(size) }
        let origin = CGPoint(
            x: ((size.width - total.width * zoom) / 2).rounded(),
            y: (margins.top + (size.height - margins.top - margins.bottom - total.height * zoom) / 2).rounded())
        place = CGRect(
            x: origin.x + padding.left * zoom, y: origin.y + padding.top * zoom, width: area.width * zoom, height: area.height * zoom)
        shown = area

        let radius = model.isShaped ? 0 : look.cornerRadius(forContent: area.size) * zoom
        self.radius = model.isShaped ? OutputLook.systemCornerRadius * zoom : radius
        let canvas = CGRect(origin: origin, size: CGSize(width: total.width * zoom, height: total.height * zoom))
        surround.show(look, at: EditorSurround.Place(
            canvas: canvas, content: place, cornerRadius: self.radius, zoom: zoom, density: zoom * (window?.backingScaleFactor ?? 2)))
        host.show(
            MarkBackground(bitmap: picture, origin: .zero, scale: model.scale), area: area, in: place, cornerRadius: radius, isSettled: isSettled)
        cropping.show(model.crop.map { host.rect(inView: $0.area) }, in: place)
        placeText()
        model.controller.reach = 9 / zoom
        if model.shownZoom != zoom { DispatchQueue.main.async { [model] in model.shownZoom = zoom } }
    }

    // MARK: Text

    /// Follows what is known about the text of the image.
    func show(_ reader: PictureReader) {
        guard reader.content != nil || reader.isReading else {
            text?.removeFromSuperview()
            text = nil
            return
        }
        if reader.content != nil, text?.hasContent == false {
            text?.removeFromSuperview()
            text = nil
        }
        let view = text ?? PictureTextView(pixels: reader.pixels)
        if text == nil {
            view.onCopy = { [model] in model.copyText($0) }
            view.onUnlit = { reader.isLit = false }
            addSubview(view)
            text = view
            placeText()
            if let content = reader.content { view.show(content) }
        }
        view.isWaiting = reader.isReading
        view.isLit = reader.isLit
    }

    private func placeText() {
        text?.frame = place
        text?.cornerRadius = radius
    }

    // MARK: Zoom

    func fit() {
        model.zoom = nil
        arrange()
    }

    func zoom(by factor: CGFloat, around event: NSEvent, isSettled: Bool) {
        zoom(to: model.shownZoom * factor, around: event, isSettled: isSettled)
    }

    /// Keeps what lies under the pointer where it is.
    func zoom(to wanted: CGFloat, around event: NSEvent, isSettled: Bool = true) {
        guard let scrollView = enclosingScrollView else { return }
        let pointer = convert(event.locationInWindow, from: nil), point = host.point(inDocument: pointer)
        let offset = CGPoint(x: pointer.x - scrollView.contentView.bounds.minX, y: pointer.y - scrollView.contentView.bounds.minY)
        let zoom = wanted.clamped(to: Self.zoomLimits)
        model.zoom = zoom
        model.shownZoom = zoom
        arrange(isSettled: isSettled)
        let target = host.rect(inView: CGRect(origin: point, size: .zero)).origin
        scrollView.contentView.scroll(to: CGPoint(x: target.x - offset.x, y: target.y - offset.y))
        scrollView.reflectScrolledClipView(scrollView.contentView)
    }

    // MARK: Pointer

    private func point(_ event: NSEvent) -> CGPoint { host.point(inDocument: convert(event.locationInWindow, from: nil)) }

    override func mouseDown(with event: NSEvent) {
        if host.isTyping { return host.endTyping() }
        window?.makeFirstResponder(self)
        // Beside the text the image is what it was before.
        model.text.reset()
        if let crop = model.crop {
            crop.pointerDown(at: point(event), reach: 14 / model.shownZoom)
        } else {
            _ = model.controller.pointerDown(at: point(event), clicks: event.clickCount)
        }
        updateCursor(event)
    }

    override func mouseDragged(with event: NSEvent) {
        let isProportional = event.modifierFlags.contains(.shift), isCentered = event.modifierFlags.contains(.option)
        if let crop = model.crop {
            crop.pointerDragged(to: point(event), proportional: isProportional, fromCenter: isCentered)
        } else {
            model.controller.pointerDragged(to: point(event), proportional: isProportional, fromCenter: isCentered)
        }
        autoscroll(with: event)
    }

    override func mouseUp(with event: NSEvent) {
        if let crop = model.crop { crop.pointerUp() } else { model.controller.pointerUp() }
        updateCursor(event)
    }

    override func mouseMoved(with event: NSEvent) { updateCursor(event) }
    override func cursorUpdate(with event: NSEvent) { updateCursor(event) }

    private func updateCursor(_ event: NSEvent) {
        let point = point(event)
        if let crop = model.crop { return crop.cursor(at: point, reach: 14 / model.shownZoom).set() }
        let isInside = shown.contains(point)
        (isInside ? model.controller.cursor(at: point) ?? .arrow : .arrow).set()
    }

    // MARK: Keyboard

    override func keyDown(with event: NSEvent) {
        if model.crop != nil { return cropKey(event) }
        if let text, event.keyCode == 53 { return text.selectedText != nil ? text.clearSelection() : model.text.reset() }
        let isPlain = event.modifierFlags.isDisjoint(with: [.command, .control, .option])
        if event.keyCode == 48, isPlain, let text, text.hasContent, window?.firstResponder !== text {
            window?.makeFirstResponder(text)
            return text.keyDown(with: event)
        }
        if let command = MarkController.Command(event, step: 1 / model.scale), model.controller.perform(command) { return }
        if event.keyCode == 53, model.controller.perform(.deselect) { return }
        if isPlain, event.keyCode == 31 { return model.toggleText() }
        if isPlain, event.keyCode == 17, !event.isARepeat { return model.onTranslate?() ?? () }
        if isPlain, let tool = event.charactersIgnoringModifiers.flatMap({ MarkTool(digit: $0) }) { return model.controller.choose(tool) }
        super.keyDown(with: event)
    }

    private func cropKey(_ event: NSEvent) {
        let step: CGFloat = event.modifierFlags.contains(.shift) ? 10 : 1
        let change = event.modifierFlags.contains(.command) ? model.crop?.grow : model.crop?.nudge
        switch event.keyCode {
        case 36, 76: model.endCropping(applying: true)
        case 53: model.endCropping(applying: false)
        case 123: change?(-step, 0)
        case 124: change?(step, 0)
        case 125: change?(0, step)
        case 126: change?(0, -step)
        default: super.keyDown(with: event)
        }
    }

    // The menu sends these to whatever has the keyboard.

    @objc func undo(_ sender: Any?) { _ = model.controller.perform(.undo) }
    @objc func redo(_ sender: Any?) { _ = model.controller.perform(.redo) }
    @objc func delete(_ sender: Any?) { _ = model.controller.perform(.delete) }
    @objc override func selectAll(_ sender: Any?) { text?.selectAll(sender) }
}

extension EditorCanvasView: NSMenuItemValidation {
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(undo(_:)): model.crop == nil && model.controller.canUndo
        case #selector(redo(_:)): model.crop == nil && model.controller.canRedo
        case #selector(selectAll(_:)): text?.hasText == true
        default: true
        }
    }
}
