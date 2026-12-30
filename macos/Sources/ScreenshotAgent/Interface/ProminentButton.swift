import AppKit
import ScreenshotKit

/// The one button that stands out: what Return does.
final class ProminentButton: GlassButton {
    private let fill = CAGradientLayer()
    private let color: NSColor
    private let face: (symbol: String, title: String)
    private var confirming: Task<Void, Never>?

    /// `isWide` leaves the width to whatever is around it.
    init(
        symbol: String, title: String, key: String = "", color: NSColor = .controlAccentColor, isWide: Bool = false, target: AnyObject?,
        action: Selector
    ) {
        self.color = color
        face = (symbol, title)
        super.init(.action, frame: .zero)
        self.target = target
        self.action = action
        layer?.insertSublayer(fill, at: 0)
        fill.zPosition = -1
        fill.shadowOffset = CGSize(width: 0, height: 2)
        fill.shadowRadius = 6
        fill.shadowOpacity = 0.35
        contentTintColor = .white
        imagePosition = .imageLeading
        imageHugsTitle = true
        apply(symbol, title)
        name(title, key: key)
        heightAnchor.constraint(equalToConstant: BarButton.barHeight).isActive = true
        if !isWide { widthAnchor.constraint(equalToConstant: ceil(attributedTitle.size().width) + 48).isActive = true }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Says for a moment that it has worked. The width stays as it is.
    func confirm(_ title: String) {
        confirming?.cancel()
        apply("checkmark", title)
        confirming = Task { [weak self] in
            guard (try? await Task.sleep(for: .seconds(1.4))) != nil, let self else { return }
            self.apply(self.face.symbol, self.face.title)
        }
    }

    private func apply(_ symbol: String, _ title: String) {
        attributedTitle = NSAttributedString(string: title, attributes: [
            .font: NSFont.systemFont(ofSize: 13, weight: .semibold), .foregroundColor: NSColor.white,
        ])
        image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 11.5, weight: .bold))
    }

    override func layout() {
        super.layout()
        fill.frame = bounds
        fill.cornerRadius = bounds.height / 2
        refresh()
    }

    override func refresh() {
        let isContrasting = AccessOptions.current.isContrasting
        alphaValue = isEnabled ? 1 : 0.5
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let accent = color.underWhite
            let light = accent.blended(withFraction: isHighlighted || isContrasting ? 0 : 0.18, of: .white) ?? accent
            let deep = isHighlighted ? accent.blended(withFraction: 0.18, of: .black) ?? accent : accent
            fill.colors = isFlipped ? [light.cgColor, deep.cgColor] : [deep.cgColor, light.cgColor]
            fill.borderColor = NSColor.white.withAlphaComponent(isContrasting || isFocused ? 1 : 0.28).cgColor
            fill.borderWidth = isContrasting || isFocused ? 1.5 : 0.75
            fill.shadowColor = accent.cgColor
        }
    }
}
