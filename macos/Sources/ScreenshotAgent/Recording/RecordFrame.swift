import AppKit
import ScreenshotKit

/// Shows what is recorded: everything else gets a little darker, and red corners mark the area. Lets every click through
/// and is never part of the movie.
final class RecordFrame {
    private let panel: NSPanel
    private let content: RecordFrameView

    init(around target: RecordTarget) {
        let display = target.display
        content = RecordFrameView(target.area.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY))
        panel = NSPanel(
            contentRect: Desktop.flipped(display.frame), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = RecordLevel.frame
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.animationBehavior = .none
        panel.contentView = content
        // Only a frame. The controls say everything about the recording.
        panel.setAccessibilityElement(false)
    }

    func appear() {
        panel.alphaValue = 0
        panel.orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.15; panel.animator().alphaValue = 1 }
    }

    /// Brighter while it records, because the user works with what is around, too.
    func show(isRecording: Bool) { content.show(isRecording: isRecording) }

    func disappear() {
        guard panel.contentView != nil else { return }
        panel.orderOut(nil)
        panel.contentView = nil
        panel.close()
    }
}

final class RecordFrameView: NSView {
    private static let corner: CGFloat = 22
    private static let thickness: CGFloat = 3

    private let area: CGRect
    private let shade = CAShapeLayer()
    /// Below the corners, for those who can hardly see red on what is around them.
    private let casing = CAShapeLayer()
    private let corners = CAShapeLayer()

    override var isFlipped: Bool { true }

    init(_ area: CGRect) {
        self.area = area
        super.init(frame: .zero)
        wantsLayer = true
        shade.fillRule = .evenOdd
        shade.fillColor = .black
        shade.opacity = 0.3
        casing.strokeColor = .white
        casing.lineWidth = Self.thickness + 3
        casing.isHidden = !AccessOptions.current.isContrasting
        corners.strokeColor = NSColor.systemRed.cgColor
        corners.lineWidth = Self.thickness
        for line in [casing, corners] {
            line.fillColor = nil
            line.lineCap = .round
            line.lineJoin = .round
        }
        for sublayer in [shade, casing, corners] { layer?.addSublayer(sublayer) }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    func show(isRecording: Bool) { shade.opacity = isRecording ? 0.14 : 0.3 }

    override func layout() {
        super.layout()
        let path = CGMutablePath()
        path.addRect(bounds)
        path.addRect(area)
        shade.path = path
        corners.path = cornerPath()
        casing.path = corners.path
    }

    /// Outside of the area.
    private func cornerPath() -> CGPath {
        let frame = area.insetBy(dx: -Self.thickness / 2 - 1, dy: -Self.thickness / 2 - 1)
        let length = min(Self.corner, frame.width / 3, frame.height / 3), path = CGMutablePath()
        for (x, y, dx, dy) in [
            (frame.minX, frame.minY, 1.0, 1.0), (frame.maxX, frame.minY, -1.0, 1.0), (frame.maxX, frame.maxY, -1.0, -1.0), (frame.minX, frame.maxY, 1.0, -1.0),
        ] {
            path.move(to: CGPoint(x: x + length * dx, y: y))
            path.addLine(to: CGPoint(x: x, y: y))
            path.addLine(to: CGPoint(x: x, y: y + length * dy))
        }
        return path
    }
}
