import AppKit
import QuartzCore

/// A soft band of light that passes over a picture for as long as it is being read.
final class ReadingLight {
    private static let fading = 0.24

    private var band: CAGradientLayer?

    func begin(in layer: CALayer) {
        guard band == nil else { return }
        // In a color, because pictures are white more often than not.
        let band = CAGradientLayer(), color = NSColor.controlAccentColor
        band.colors = [0, 0.1, 0.3, 0.1, 0].map { color.withAlphaComponent($0).cgColor }
        band.startPoint = CGPoint(x: 0, y: 0.32)
        band.endPoint = CGPoint(x: 1, y: 0.68)
        band.locations = [-0.6, -0.42, -0.3, -0.18, 0]
        band.frame = layer.bounds
        layer.addSublayer(band)
        self.band = band
        let pass = CABasicAnimation(keyPath: "locations")
        pass.toValue = [1, 1.18, 1.3, 1.42, 1.6] as [NSNumber]
        pass.duration = 1.5
        pass.repeatCount = .infinity
        pass.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        band.add(pass, forKey: "pass")
    }

    /// Fades away wherever it is.
    func end(isCalm: Bool) {
        guard let band else { return }
        self.band = nil
        guard !isCalm else { return band.removeFromSuperlayer() }
        CATransaction.begin()
        CATransaction.setAnimationDuration(Self.fading)
        CATransaction.setCompletionBlock { band.removeFromSuperlayer() }
        band.opacity = 0
        CATransaction.commit()
    }
}
