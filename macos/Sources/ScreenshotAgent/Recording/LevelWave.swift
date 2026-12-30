import AppKit
import ScreenshotKit

/// How loud something is, as a few bars next to it. They lie flat while it is silent.
final class LevelWave: NSView {
    /// How far each bar rises when it is as loud as can be.
    private static let heights: [CGFloat] = [0.38, 0.76, 1, 0.62, 0.86, 0.48]
    private static let width: CGFloat = 2, gap: CGFloat = 2.5, height: CGFloat = 17

    /// From 0 to 1.
    var level = 0.0 { didSet { if level != oldValue { move() } } }

    private let bars = LevelWave.heights.map { _ in CALayer() }

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        for (index, bar) in bars.enumerated() {
            bar.backgroundColor = NSColor.success.cgColor
            bar.cornerRadius = Self.width / 2
            bar.position = CGPoint(x: Self.width / 2 + CGFloat(index) * (Self.width + Self.gap), y: Self.height / 2)
            bar.bounds = CGRect(x: 0, y: 0, width: Self.width, height: Self.width)
            layer?.addSublayer(bar)
        }
        let count = CGFloat(Self.heights.count)
        widthAnchor.constraint(equalToConstant: count * Self.width + (count - 1) * Self.gap).isActive = true
        heightAnchor.constraint(equalToConstant: Self.height).isActive = true
        setAccessibilityElement(true)
        setAccessibilityRole(.levelIndicator)
        setAccessibilityLabel(L("movie.volume"))
        setAccessibilityMinValue(0)
        setAccessibilityMaxValue(1)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    // It changes all the time, so it is only told to those who ask.
    override func accessibilityValue() -> Any? { level }
    override func accessibilityValueDescription() -> String? { level.formatted(.percent.precision(.fractionLength(0))) }

    private func move() {
        CATransaction.begin()
        // As long as it takes until the next level comes.
        CATransaction.setAnimationDuration(0.1)
        for (bar, height) in zip(bars, Self.heights) {
            bar.bounds.size.height = max(Self.height * height * CGFloat(min(max(level, 0), 1)), Self.width)
        }
        CATransaction.commit()
    }
}
