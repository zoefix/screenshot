import AppKit
import QuartzCore

/// Darkens a picture except for its text, and lets a light pass over it while it is being read.
nonisolated final class PictureVeil: CALayer {
    private let shade = CAShapeLayer()
    private var beam: CAGradientLayer?
    /// Everything but the text, in pixels of the picture.
    private var shape: CGPath?
    private var pixels = CGSize(width: 1, height: 1)

    override init() {
        super.init()
        masksToBounds = true
        cornerCurve = .continuous
        shade.fillColor = CGColor(gray: 0, alpha: 0.5)
        shade.opacity = 0
        addSublayer(shade)
    }

    override init(layer: Any) { super.init(layer: layer) }
    required init?(coder: NSCoder) { fatalError() }

    var isLit = false {
        didSet {
            guard isLit != oldValue else { return }
            CATransaction.begin()
            CATransaction.setAnimationDuration(isLit ? 0.32 : 0.18)
            shade.opacity = isLit ? 1 : 0
            CATransaction.commit()
        }
    }

    var isWaiting = false {
        didSet {
            guard isWaiting != oldValue else { return }
            if isWaiting { addBeam() } else { removeBeam() }
        }
    }

    /// `areas` are those of the lines.
    func show(_ areas: [CGRect], of pixels: CGSize) {
        self.pixels = pixels
        guard !areas.isEmpty else {
            shape = nil
            return
        }
        let holes = CGMutablePath(), whole = CGRect(origin: .zero, size: pixels)
        for area in areas {
            let breadth = min(area.width, area.height), hole = area.insetBy(dx: -0.22 * breadth, dy: -0.12 * breadth).intersection(whole)
            guard !hole.isEmpty else { continue }
            let radius = min(0.28 * breadth, hole.width / 2, hole.height / 2)
            holes.addRoundedRect(in: hole, cornerWidth: radius, cornerHeight: radius)
        }
        shape = CGPath(rect: whole, transform: nil).subtracting(holes, using: .winding)
        setNeedsLayout()
    }

    override func layoutSublayers() {
        super.layoutSublayers()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        shade.frame = bounds
        var scale = CGAffineTransform(scaleX: bounds.width / max(pixels.width, 1), y: bounds.height / max(pixels.height, 1))
        shade.path = shape?.copy(using: &scale)
        beam?.frame = bounds
        CATransaction.commit()
    }

    // MARK: Waiting

    private func addBeam() {
        // In a color, because pictures are white more often than not.
        let beam = CAGradientLayer(), color = NSColor.controlAccentColor
        beam.colors = [color.withAlphaComponent(0).cgColor, color.withAlphaComponent(0.34).cgColor, color.withAlphaComponent(0).cgColor]
        beam.startPoint = CGPoint(x: 0, y: 0.35)
        beam.endPoint = CGPoint(x: 1, y: 0.65)
        beam.locations = [-0.4, -0.2, 0]
        beam.frame = bounds
        addSublayer(beam)
        self.beam = beam
        let isCalm = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        let motion = CABasicAnimation(keyPath: isCalm ? "opacity" : "locations")
        motion.fromValue = isCalm ? 0.3 as NSNumber : [-0.4, -0.2, 0] as [NSNumber] as NSArray
        motion.toValue = isCalm ? 1 as NSNumber : [1, 1.2, 1.4] as [NSNumber] as NSArray
        motion.duration = isCalm ? 1.4 : 1.1
        motion.autoreverses = isCalm
        motion.repeatCount = .infinity
        motion.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        if isCalm { beam.locations = [0, 0.5, 1] }
        beam.add(motion, forKey: "pass")
    }

    private func removeBeam() {
        beam?.removeFromSuperlayer()
        beam = nil
    }
}
