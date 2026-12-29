import AppKit

/// A quiet line of keys and what they do. Without a key only the text is shown.
final class KeyHints: NSStackView {
    init(_ hints: [(key: String, label: String)]) {
        super.init(frame: .zero)
        orientation = .horizontal
        spacing = 14
        for hint in hints { addArrangedSubview(Self.pair(hint.key, hint.label)) }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// A key as it is on the keyboard.
    static func cap(_ key: String) -> NSView {
        let cap = NSTextField.plain(size: 10, weight: .semibold, color: .white.withAlphaComponent(0.92))
        cap.stringValue = key
        cap.alignment = .center
        let holder = NSView()
        holder.wantsLayer = true
        holder.layer?.backgroundColor = NSColor.white.withAlphaComponent(0.18).cgColor
        holder.layer?.cornerRadius = 5
        holder.layer?.cornerCurve = .continuous
        cap.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(cap)
        NSLayoutConstraint.activate([
            holder.heightAnchor.constraint(equalToConstant: 17),
            holder.widthAnchor.constraint(greaterThanOrEqualToConstant: 18),
            cap.centerYAnchor.constraint(equalTo: holder.centerYAnchor),
            cap.leadingAnchor.constraint(equalTo: holder.leadingAnchor, constant: 5),
            cap.trailingAnchor.constraint(equalTo: holder.trailingAnchor, constant: -5),
        ])
        return holder
    }

    private static func pair(_ key: String, _ label: String) -> NSView {
        let holder = cap(key)
        let text = NSTextField.plain(size: 11, color: .white.withAlphaComponent(0.86))
        text.stringValue = label
        let shadow = NSShadow()
        shadow.shadowColor = .black.withAlphaComponent(0.5)
        shadow.shadowBlurRadius = 3
        text.shadow = shadow
        holder.isHidden = key.isEmpty
        let pair = NSStackView(views: [holder, text])
        pair.spacing = 5
        return pair
    }
}
