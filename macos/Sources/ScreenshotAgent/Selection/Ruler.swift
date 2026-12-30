import AppKit
import ScreenshotCore
import ScreenshotKit

/// Measures the space around the pointer: how far its color goes on in every direction, in pixels.
final class Ruler: NSView {
    private static let tolerance: UInt8 = 10

    private let halo = CAShapeLayer()
    private let lines = CAShapeLayer()
    private let label = NSTextField.plain(size: 12.5, weight: .semibold, digits: true, color: .white)
    private lazy var badge = GlassView(label, insets: NSEdgeInsets(top: 5, left: 10, bottom: 5, right: 10), cornerRadius: 13, isDark: true)

    override var isFlipped: Bool { true }

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        for (layer, color, width) in [(halo, NSColor.white, 3.5), (lines, NSColor.systemPink, 1.5)] {
            layer.fillColor = nil
            layer.strokeColor = color.cgColor
            layer.lineWidth = width
            layer.lineCap = .square
            self.layer?.addSublayer(layer)
        }
        halo.opacity = 0.75
        addSubview(badge)
        setAccessibilityElement(true)
        setAccessibilityRole(.staticText)
        setAccessibilityLabel(L("keys.ruler"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func accessibilityValue() -> Any? { label.stringValue }
    override func accessibilityChildren() -> [Any]? { [] }

    /// Returns what was measured, or nil outside of the picture. `point` is in desktop points.
    func measure(_ frame: Frame, at point: CGPoint) -> CGSize? {
        let display = frame.display, pixel = display.pixel(at: point)
        guard let reach = frame.picture.read(nil, { PixelProbe.reach(in: $0, x: pixel.x, y: pixel.y, tolerance: Self.tolerance) }) else { return nil }
        let size = CGSize(width: reach.left + reach.right + 1, height: reach.up + reach.down + 1)
        let left = CGFloat(pixel.x - reach.left) / display.scale, right = CGFloat(pixel.x + reach.right + 1) / display.scale
        let top = CGFloat(pixel.y - reach.up) / display.scale, bottom = CGFloat(pixel.y + reach.down + 1) / display.scale
        let center = CGPoint(x: (CGFloat(pixel.x) + 0.5) / display.scale, y: (CGFloat(pixel.y) + 0.5) / display.scale)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let path = CGMutablePath()
        path.move(to: CGPoint(x: left, y: center.y))
        path.addLine(to: CGPoint(x: right, y: center.y))
        path.move(to: CGPoint(x: center.x, y: top))
        path.addLine(to: CGPoint(x: center.x, y: bottom))
        for x in [left, right] {
            path.move(to: CGPoint(x: x, y: center.y - 5))
            path.addLine(to: CGPoint(x: x, y: center.y + 5))
        }
        for y in [top, bottom] {
            path.move(to: CGPoint(x: center.x - 5, y: y))
            path.addLine(to: CGPoint(x: center.x + 5, y: y))
        }
        halo.path = path
        lines.path = path
        label.stringValue = "\(Int(size.width)) × \(Int(size.height))"
        let room = badge.fittingSize
        badge.frame = CGRect(origin: Placement.loupe(size: room, at: center, in: bounds, distance: 14), size: room)
        CATransaction.commit()
        return size
    }
}
