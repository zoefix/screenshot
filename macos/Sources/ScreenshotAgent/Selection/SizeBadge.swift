import AppKit
import ScreenshotKit

/// The size of the selection and the style its image will have. A click changes the style.
final class SizeBadge: NSView {
    var onPress: (() -> Void)?
    var onFocusChange: ((Bool) -> Void)?

    private let size = NSTextField.plain(size: 12.5, weight: .semibold, digits: true, color: .white)
    private let style = NSTextField.plain(size: 12, color: .white.withAlphaComponent(0.72))
    private let row: NSStackView

    init() {
        row = NSStackView(views: [size, style])
        row.spacing = 8
        super.init(frame: .zero)
        let glass = GlassView(row, insets: NSEdgeInsets(top: 6, left: 12, bottom: 6, right: 12), cornerRadius: 14)
        glass.translatesAutoresizingMaskIntoConstraints = false
        addSubview(glass)
        NSLayoutConstraint.activate([
            glass.topAnchor.constraint(equalTo: topAnchor), glass.bottomAnchor.constraint(equalTo: bottomAnchor),
            glass.leadingAnchor.constraint(equalTo: leadingAnchor), glass.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
        setAccessibilityElement(true)
        setAccessibilityRole(.button)
        setAccessibilityLabel(L("action.style"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Without a style it only shows the size, for as long as the area is being drawn.
    func show(_ pixels: CGSize, style name: String?) {
        size.stringValue = "\(Int(pixels.width)) × \(Int(pixels.height))"
        style.stringValue = name ?? ""
        style.isHidden = name == nil
        setAccessibilityValue(name)
    }

    override func mouseEntered(with event: NSEvent) {
        guard !style.isHidden else { return }
        style.textColor = .white
        onFocusChange?(true)
    }

    override func mouseExited(with event: NSEvent) {
        style.textColor = .white.withAlphaComponent(0.72)
        onFocusChange?(false)
    }

    override func mouseDown(with event: NSEvent) { if !style.isHidden { onPress?() } }

    override func accessibilityPerformPress() -> Bool {
        onPress?()
        return true
    }
}

extension OutputStyle {
    var name: String { L("style.\(rawValue)") }
}
