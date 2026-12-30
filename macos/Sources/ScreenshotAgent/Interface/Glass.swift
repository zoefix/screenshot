import AppKit
import ScreenshotKit

/// The system's glass around some content.
final class GlassView: NSGlassEffectView {
    /// For white text on glass that may lie above anything, even a white page. What is at least 72 % white keeps 4.5 to 1 with it.
    private static let shade = NSColor.black.withAlphaComponent(0.5)
    private static let solid = NSColor(white: 0.13, alpha: 1)

    private let holder = FlippedView()
    private let isDark: Bool

    init(_ content: NSView, insets: NSEdgeInsets, cornerRadius: CGFloat, isDark: Bool = false) {
        self.isDark = isDark
        super.init(frame: .zero)
        if isDark { appearance = NSAppearance(named: .darkAqua) }
        holder.wantsLayer = true
        holder.layer?.cornerCurve = .continuous
        self.cornerRadius = cornerRadius
        content.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(content)
        NSLayoutConstraint.activate([
            content.topAnchor.constraint(equalTo: holder.topAnchor, constant: insets.top),
            content.leadingAnchor.constraint(equalTo: holder.leadingAnchor, constant: insets.left),
            holder.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: insets.right),
            holder.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: insets.bottom),
        ])
        contentView = holder
        adapt()
        NSWorkspace.shared.notificationCenter.addObserver(
            self, selector: #selector(adapt), name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var cornerRadius: CGFloat { didSet { holder.layer?.cornerRadius = cornerRadius } }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        adapt()
    }

    /// The glass takes on the brightness of a white page whatever its own tint is, so the shade has to come from its content.
    @objc private func adapt() {
        let options = AccessOptions.current
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let clear: NSColor? = isDark ? Self.shade : nil, solid: NSColor = isDark ? Self.solid : .windowBackgroundColor
            holder.layer?.backgroundColor = (options.isSolid ? solid : clear)?.cgColor
            holder.layer?.borderColor = NSColor.labelColor.cgColor
            holder.layer?.borderWidth = options.isContrasting ? 1 : 0
        }
    }
}

final class FlippedView: NSView {
    override var isFlipped: Bool { true }
}

extension NSTextField {
    static func plain(size: CGFloat, weight: NSFont.Weight = .regular, digits: Bool = false, color: NSColor = .labelColor) -> NSTextField {
        let label = NSTextField(labelWithString: "")
        label.font = digits ? .monospacedDigitSystemFont(ofSize: size, weight: weight) : .systemFont(ofSize: size, weight: weight)
        label.textColor = color
        label.lineBreakMode = .byTruncatingTail
        return label
    }
}
