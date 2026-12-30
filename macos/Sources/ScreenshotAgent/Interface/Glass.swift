import AppKit

/// The system's glass around some content.
final class GlassView: NSGlassEffectView {
    /// For white text on glass that may lie above anything, even a white page.
    private static let shade = NSColor.black.withAlphaComponent(0.3)

    private let holder = FlippedView()

    init(_ content: NSView, insets: NSEdgeInsets, cornerRadius: CGFloat, isDark: Bool = false) {
        super.init(frame: .zero)
        self.cornerRadius = cornerRadius
        if isDark {
            appearance = NSAppearance(named: .darkAqua)
            // The glass takes on the brightness of a white page whatever its own tint is.
            holder.wantsLayer = true
            holder.layer?.backgroundColor = Self.shade.cgColor
            holder.layer?.cornerRadius = cornerRadius
            holder.layer?.cornerCurve = .continuous
        }
        content.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(content)
        NSLayoutConstraint.activate([
            content.topAnchor.constraint(equalTo: holder.topAnchor, constant: insets.top),
            content.leadingAnchor.constraint(equalTo: holder.leadingAnchor, constant: insets.left),
            holder.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: insets.right),
            holder.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: insets.bottom),
        ])
        contentView = holder
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }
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
