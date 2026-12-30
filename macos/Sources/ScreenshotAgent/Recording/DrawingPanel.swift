import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// Lies over what is recorded and has nothing on it but the marks. Takes the mouse and the keyboard only while somebody draws,
/// without activating the app.
final class DrawingPanel: NSPanel {
    let content: DrawingView

    /// `area` is in desktop points.
    init(on area: CGRect, controller: MarkController, fadeOut: Double) {
        content = DrawingView(controller: controller, size: area.size)
        super.init(contentRect: Desktop.flipped(area), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = RecordLevel.drawing
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        animationBehavior = .none
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovable = false
        ignoresMouseEvents = true
        contentView = content
        content.host.fadeOut = fadeOut
        setAccessibilityLabel(L("record.draw"))
        orderFrontRegardless()
    }

    var isDrawing = false {
        didSet {
            guard isDrawing != oldValue else { return }
            // Said explicitly, it also holds where there is nothing to be seen, which is nearly everywhere.
            ignoresMouseEvents = !isDrawing
            if isDrawing {
                makeKeyAndOrderFront(nil)
                makeFirstResponder(content)
            } else {
                resignKey()
                NSCursor.arrow.set()
            }
        }
    }

    override var canBecomeKey: Bool { isDrawing }
    override var canBecomeMain: Bool { false }
    /// Borderless windows are otherwise kept below the menu bar.
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    func release() {
        orderOut(nil)
        content.host.release()
        contentView = nil
        close()
    }
}

/// The marks, in points from the top left corner of what is recorded.
final class DrawingView: NSView {
    /// Without the handles of a mark that is selected, because they would be in the movie.
    private(set) lazy var host = MarkHost(view: self, controller: controller) { [self] marks, _ in layer?.addSublayer(marks) }
    /// The hand has let go.
    var onStroke: (() -> Void)?
    var onKey: ((NSEvent) -> Bool)?
    private let controller: MarkController

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    init(controller: MarkController, size: CGSize) {
        self.controller = controller
        super.init(frame: CGRect(origin: .zero, size: size))
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        let options: NSTrackingArea.Options = [.mouseMoved, .mouseEnteredAndExited, .cursorUpdate, .activeAlways, .inVisibleRect]
        addTrackingArea(NSTrackingArea(rect: .zero, options: options, owner: self))
        setAccessibilityElement(true)
        setAccessibilityRole(.layoutArea)
        setAccessibilityLabel(L("record.draw"))
        setAccessibilityHelp(L("access.draw.help"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        // Nothing is known about the picture below: it goes on moving.
        host.show(nil, area: bounds, in: bounds)
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        needsLayout = true
    }

    func refresh() { host.refresh() }

    // MARK: Input

    override func mouseMoved(with event: NSEvent) { NSCursor.crosshair.set() }
    override func cursorUpdate(with event: NSEvent) { NSCursor.crosshair.set() }
    override func mouseExited(with event: NSEvent) { NSCursor.arrow.set() }

    override func mouseDown(with event: NSEvent) { _ = controller.pointerDown(at: point(of: event)) }

    override func mouseDragged(with event: NSEvent) {
        let flags = event.modifierFlags
        controller.pointerDragged(to: point(of: event), proportional: flags.contains(.shift), fromCenter: flags.contains(.option))
    }

    override func mouseUp(with event: NSEvent) {
        controller.pointerUp()
        onStroke?()
    }

    override func keyDown(with event: NSEvent) { if onKey?(event) != true { NSSound.beep() } }

    /// There is no menu that would do these.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        event.modifierFlags.contains(.command) && onKey?(event) == true || super.performKeyEquivalent(with: event)
    }

    private func point(of event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }
}
