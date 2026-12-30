import AppKit
import ScreenshotKit

/// A quiet line of keys and what they do. Without a key only the text is shown. VoiceOver knows all of this from the buttons themselves.
final class KeyHints: NSStackView {
    private let shade: SoftShade?

    /// On glass the words need nothing behind them.
    init(_ hints: [(key: String, label: String)], isOnGlass: Bool = false) {
        shade = isOnGlass ? nil : SoftShade()
        super.init(frame: .zero)
        orientation = .horizontal
        spacing = 14
        wantsLayer = true
        if let shade { layer?.addSublayer(shade.layer) }
        for hint in hints { addArrangedSubview(Self.pair(hint.key, hint.label)) }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        shade?.lie(behind: bounds)
    }

    /// A key as it is on the keyboard.
    static func cap(_ key: String) -> NSView {
        let cap = NSTextField.plain(size: 10, weight: .semibold, color: .white)
        cap.stringValue = key
        cap.alignment = .center
        cap.setAccessibilityElement(false)
        let holder = NSView()
        holder.wantsLayer = true
        holder.layer?.backgroundColor = NSColor.white.withAlphaComponent(0.16).cgColor
        holder.layer?.borderColor = .white
        holder.layer?.borderWidth = AccessOptions.current.isContrasting ? 1 : 0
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
        let text = NSTextField.plain(size: 11, color: .white.withAlphaComponent(0.94))
        text.stringValue = label
        text.setAccessibilityElement(false)
        holder.isHidden = key.isEmpty
        let pair = NSStackView(views: [holder, text])
        pair.spacing = 5
        return pair
    }
}
