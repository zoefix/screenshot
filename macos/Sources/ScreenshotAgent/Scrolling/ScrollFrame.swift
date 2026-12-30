import AppKit

/// Darkens everything around the area a little and lets every click and scroll through.
final class ScrollFrame {
    private let panel: NSPanel

    /// `area` is in desktop points.
    init(around area: CGRect, on display: Display) {
        panel = NSPanel(
            contentRect: Desktop.flipped(display.frame), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.animationBehavior = .none
        panel.setAccessibilityElement(false)
        panel.contentView = ScrollFrameView(area.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY))
    }

    func appear() {
        panel.alphaValue = 0
        panel.orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.15; panel.animator().alphaValue = 1 }
    }

    func disappear() {
        guard panel.isVisible else { return }
        panel.orderOut(nil)
        panel.contentView = nil
        panel.close()
    }
}

private final class ScrollFrameView: NSView {
    private let area: CGRect
    private let shade = CAShapeLayer()
    private let outline = CAShapeLayer()

    override var isFlipped: Bool { true }

    init(_ area: CGRect) {
        self.area = area
        super.init(frame: .zero)
        wantsLayer = true
        shade.fillRule = .evenOdd
        shade.fillColor = NSColor.black.withAlphaComponent(0.3).cgColor
        outline.fillColor = nil
        outline.strokeColor = NSColor.controlAccentColor.cgColor
        outline.lineWidth = 2
        for sublayer in [shade, outline] { layer?.addSublayer(sublayer) }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        // Outside of the area: whatever lies in it would be in the image.
        let path = CGMutablePath()
        path.addRect(bounds)
        path.addRect(area)
        shade.path = path
        outline.path = CGPath(rect: area.insetBy(dx: -1.5, dy: -1.5), transform: nil)
    }
}
