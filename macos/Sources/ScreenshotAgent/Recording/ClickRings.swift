import AppKit
import ScreenshotKit

/// A ring around every click on a display. A window of its own, so the system puts it into the movie for nothing.
final class ClickRings {
    /// Whether clicks are watched. Until then it is only there.
    var isActive = false { didSet { if isActive != oldValue { watch() } } }

    private let panel: NSPanel
    private var monitors: [Any] = []

    init(on display: Display) {
        panel = NSPanel(
            contentRect: Desktop.flipped(display.frame), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = .screenSaver
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.animationBehavior = .none
        let view = FlippedView()
        view.wantsLayer = true
        panel.contentView = view
        panel.setAccessibilityElement(false)
        panel.orderFrontRegardless()
    }

    var windowID: CGWindowID { CGWindowID(panel.windowNumber) }

    private func watch() {
        monitors.forEach(NSEvent.removeMonitor)
        monitors = []
        guard isActive else { return }
        // Pointer events need no permission, unlike those of the keyboard.
        let events: NSEvent.EventTypeMask = [.leftMouseDown, .rightMouseDown]
        if let monitor = NSEvent.addGlobalMonitorForEvents(matching: events, handler: { [weak self] _ in self?.ring() }) { monitors.append(monitor) }
    }

    func close() {
        isActive = false
        panel.orderOut(nil)
        panel.contentView = nil
        panel.close()
    }

    private func ring() {
        guard let layer = panel.contentView?.layer else { return }
        let point = Desktop.pointer, frame = Desktop.flipped(panel.frame), ring = CAShapeLayer()
        guard frame.contains(point) else { return }
        ring.path = CGPath(ellipseIn: CGRect(x: -20, y: -20, width: 40, height: 40), transform: nil)
        ring.position = CGPoint(x: point.x - frame.minX, y: point.y - frame.minY)
        ring.fillColor = NSColor.systemYellow.withAlphaComponent(0.25).cgColor
        ring.strokeColor = NSColor.systemYellow.cgColor
        ring.lineWidth = 2.5
        ring.opacity = 0
        layer.addSublayer(ring)
        let grow = CABasicAnimation(keyPath: "transform.scale"), fade = CAKeyframeAnimation(keyPath: "opacity"), both = CAAnimationGroup()
        grow.fromValue = 0.5
        grow.toValue = 1.15
        fade.values = [0, 1, 1, 0]
        fade.keyTimes = [0, 0.15, 0.5, 1]
        both.animations = AccessOptions.current.isCalm ? [fade] : [grow, fade]
        both.duration = 0.45
        both.timingFunction = CAMediaTimingFunction(name: .easeOut)
        CATransaction.begin()
        CATransaction.setCompletionBlock { ring.removeFromSuperlayer() }
        ring.add(both, forKey: "ring")
        CATransaction.commit()
    }
}
