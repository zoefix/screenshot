import AppKit
import Canvas
import ScreenshotKit

/// The surface that a large capture lies on. From here it can be dragged into any app.
final class HistoryPage: NSView {
    /// Of the picture under the pointer while it is dragged.
    private static let draggedSide: CGFloat = 240
    /// Points the mouse has to move, or a click would drag already.
    private static let hysteresis: CGFloat = 4

    private let model: HistoryModel
    private let picture = CALayer()
    private var image: CGImage?
    /// Where the image is in the picture, as a share of it.
    private var share = CGRect.zero
    /// As a share of the width of the picture.
    private var roundness: CGFloat = 0
    /// Lies over the image as soon as its text is known.
    private(set) var text: PictureTextView?
    private var start = CGPoint.zero
    private var isDragging = false

    init(_ model: HistoryModel) {
        self.model = model
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        picture.shadowColor = .black
        picture.shadowRadius = 14
        picture.shadowOffset = CGSize(width: 0, height: 6)
        picture.minificationFilter = .trilinear
        layer?.addSublayer(picture)
        setAccessibilityElement(true)
        setAccessibilityHelp(L("access.preview.help"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isFlipped: Bool { true }

    // MARK: Content

    func describe(_ entry: CaptureEntry) {
        let text = "\(entry.name), \(HistoryDates().moment(of: entry.date))"
        setAccessibilityLabel(text)
        Announcement.say(text)
    }

    /// With its text there is something in the picture to be found.
    override func accessibilityRole() -> NSAccessibility.Role? { text?.hasContent == true ? .group : .image }
    override func accessibilityCustomActions() -> [NSAccessibilityCustomAction]? { HistoryMenu.make(for: model).spokenActions }

    func show(_ new: HistoryPicture?, of entry: CaptureEntry) {
        // Without an outline, a white picture would have no visible end.
        let isOutlined = new != nil && entry.style != .transparent
        image = new?.image
        if let new, new.size.width > 0, new.size.height > 0 {
            share = CGRect(
                x: new.place.minX / new.size.width, y: new.place.minY / new.size.height, width: new.place.width / new.size.width,
                height: new.place.height / new.size.height)
            roundness = new.cornerRadius / new.size.width
        }
        withoutAnimation {
            picture.contents = new?.image
            picture.borderWidth = isOutlined ? 0.5 : 0
            // The shadow of a very long picture would take up more memory than the picture.
            picture.shadowOpacity = isOutlined && entry.kind != .long ? 0.28 : 0
        }
        paint()
    }

    /// Follows what is known about the text.
    func show(_ reader: PictureReader) {
        guard reader.content != nil || reader.isReading && reader.isLit else {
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
            if let content = reader.content { view.show(content) }
            placeText()
        }
        view.isWaiting = reader.isReading
        view.isLit = reader.isLit
    }

    private func placeText() {
        let whole = picture.frame
        text?.frame = CGRect(
            x: whole.minX + share.minX * whole.width, y: whole.minY + share.minY * whole.height, width: share.width * whole.width,
            height: share.height * whole.height)
        text?.cornerRadius = roundness * whole.width
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        paint()
    }

    private func paint() {
        let isContrasting = AccessOptions.current.isContrasting
        effectiveAppearance.performAsCurrentDrawingAppearance {
            picture.borderColor = (isContrasting ? NSColor.labelColor : NSColor.separatorColor).cgColor
        }
    }

    /// `size` is that of the picture. It stays in the middle as long as all of it can be seen.
    func arrange(_ size: CGSize, margin: CGFloat, room: CGSize) {
        let width = max(room.width, size.width + 2 * margin), height = max(room.height, size.height + 2 * margin)
        if frame.width != width || frame.height != height { setFrameSize(CGSize(width: width, height: height)) }
        let corner = CGPoint(x: (width - size.width) / 2, y: (height - size.height) / 2)
        withoutAnimation {
            picture.frame = backingAlignedRect(CGRect(origin: corner, size: size), options: .alignAllEdgesNearest)
            picture.shadowPath = CGPath(rect: picture.bounds, transform: nil)
        }
        placeText()
    }

    private func withoutAnimation(_ work: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        work()
        CATransaction.commit()
    }

    // MARK: Pointer

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func menu(for event: NSEvent) -> NSMenu? { HistoryMenu.make(for: model) }

    override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(enclosingScrollView)
        text?.clearSelection()
        start = event.locationInWindow
        if event.clickCount == 2 { model.endViewing() }
    }

    override func mouseUp(with event: NSEvent) { isDragging = false }

    override func mouseDragged(with event: NSEvent) {
        let now = event.locationInWindow, point = convert(now, from: nil)
        guard !isDragging, hypot(now.x - start.x, now.y - start.y) >= Self.hysteresis, picture.frame.contains(point)
        else { return }
        // Whether it works or not: one attempt for each press.
        isDragging = true
        guard let image, let entry = model.viewer.entry, let file = model.drag.file(for: entry, among: [entry])
        else { return }
        let zoom = enclosingScrollView?.magnification ?? 1, whole = picture.frame.size
        let factor = min(1, Self.draggedSide / (max(whole.width, whole.height) * zoom))
        let size = CGSize(width: whole.width * factor, height: whole.height * factor)
        let item = NSDraggingItem(pasteboardWriter: file as NSURL)
        item.setDraggingFrame(
            CGRect(x: point.x - size.width / 2, y: point.y - size.height / 2, width: size.width, height: size.height),
            contents: NSImage(cgImage: image, size: size))
        beginDraggingSession(with: [item], event: event, source: self)
    }
}

extension HistoryPage: NSDraggingSource {
    func draggingSession(
        _ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext
    ) -> NSDragOperation { context == .outsideApplication ? .copy : [] }

    func draggingSession(_ session: NSDraggingSession, endedAt point: NSPoint, operation: NSDragOperation) {
        isDragging = false
        if operation.isEmpty { model.drag.cancel() } else { model.drag.letGo() }
    }
}
