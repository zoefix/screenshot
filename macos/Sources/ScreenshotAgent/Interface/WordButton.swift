import AppKit
import ScreenshotKit

/// Words in a glass toolbar that can be pressed. They highlight themselves like a `BarButton`.
class WordButton: GlassButton {
    private let onPress: () -> Void
    private let height: CGFloat
    private let padding: CGFloat
    /// How bright the capsule is while nobody touches it, from 0 to 1.
    private let rest: CGFloat
    private let backdrop = CALayer()

    init(
        _ kind: Kind = .action, height: CGFloat = BarButton.side, padding: CGFloat = 12, rest: CGFloat = 0, onPress: @escaping () -> Void = {}
    ) {
        self.onPress = onPress
        self.height = height
        self.padding = padding
        self.rest = rest
        super.init(kind, frame: CGRect(x: 0, y: 0, width: 2 * padding, height: height))
        title = ""
        imagePosition = .noImage
        imageHugsTitle = true
        contentTintColor = .white
        backdrop.cornerRadius = height / 2
        backdrop.zPosition = -1
        backdrop.borderColor = .white
        layer?.addSublayer(backdrop)
        for direction in [NSLayoutConstraint.Orientation.horizontal, .vertical] {
            setContentHuggingPriority(.required, for: direction)
            setContentCompressionResistancePriority(.required, for: direction)
        }
        refresh()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Without a name of its own, VoiceOver reads the words.
    func show(_ words: NSAttributedString, name: String? = nil) {
        attributedTitle = words
        setAccessibilityLabel(name ?? words.string)
        invalidateIntrinsicContentSize()
    }

    static func words(_ text: String, size: CGFloat = 13, opacity: CGFloat = 1) -> NSAttributedString {
        NSAttributedString(string: text, attributes: [
            .font: NSFont.systemFont(ofSize: size, weight: .semibold), .foregroundColor: NSColor.white.withAlphaComponent(opacity),
        ])
    }

    override func press() { onPress() }

    override var intrinsicContentSize: NSSize {
        let symbol = imagePosition == .noImage ? 0 : (image?.size.width ?? 0) + 5
        return NSSize(width: ceil(attributedTitle.size().width) + symbol + 2 * padding, height: height)
    }

    override func layout() {
        super.layout()
        backdrop.frame = bounds
    }

    override func refresh() {
        alphaValue = isEnabled ? 1 : 0.4
        let light: CGFloat = isHighlighted ? 0.26 : isHovered && isEnabled || isFocused ? 0.12 : 0
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.12)
        backdrop.backgroundColor = CGColor(gray: 1, alpha: min(rest + light, 1))
        backdrop.borderWidth = rest > 0 && AccessOptions.current.isContrasting ? 1 : 0
        CATransaction.commit()
    }
}
