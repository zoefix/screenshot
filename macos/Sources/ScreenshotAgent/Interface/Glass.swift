import AppKit

/// The system's glass around some content.
final class GlassView: NSGlassEffectView {
    private let holder = FlippedView()

    init(_ content: NSView, insets: NSEdgeInsets, cornerRadius: CGFloat) {
        super.init(frame: .zero)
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
