import AppKit
import ScreenshotKit

/// A soft shade behind words that stand right on the screen. With it they can be read whatever is behind them.
final class SoftShade {
    /// Goes below the words, into a layer that does not cut anything off.
    let layer = CALayer()
    private let margin: CGSize

    /// `margin` is how far the darkest part reaches beyond the words.
    init(blur: CGFloat = 9, margin: CGSize = CGSize(width: 10, height: 5)) {
        self.margin = margin
        layer.shadowColor = .black
        layer.shadowOffset = .zero
        layer.shadowRadius = blur
        layer.shadowOpacity = 0.62
        layer.zPosition = -1
    }

    func lie(behind words: CGRect) {
        let area = words.insetBy(dx: -margin.width, dy: -margin.height), radius = min(area.width, area.height) / 2
        let options = AccessOptions.current
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.isHidden = words.isEmpty
        layer.frame = area
        layer.cornerRadius = radius
        // For those who see less well, a shade is not enough.
        layer.backgroundColor = options.isContrasting || options.isSolid ? CGColor(gray: 0, alpha: 0.85) : nil
        layer.shadowPath = CGPath(
            roundedRect: CGRect(origin: .zero, size: area.size), cornerWidth: radius, cornerHeight: radius, transform: nil)
        CATransaction.commit()
    }
}
