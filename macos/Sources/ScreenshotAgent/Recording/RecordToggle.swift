import AppKit
import ScreenshotKit

/// Something that is part of a recording or not. The symbol says which, crossed out when it is not. Where there is more to
/// choose, a small arrow opens a menu, and so does the other mouse button.
final class RecordToggle: BarButton {
    struct Symbol {
        let on: String
        /// Nil where the system has none. Then the line through it is drawn here.
        var off: String?
    }

    private static let arrowWidth: CGFloat = 12

    var isOn = false {
        didSet {
            guard isOn != oldValue else { return }
            showSymbol()
            tell(isOn: isOn)
            NSAccessibility.post(element: self, notification: .valueChanged)
        }
    }

    private let symbol: Symbol
    private let menuToShow: (() -> NSMenu)?
    private let hasArrow: Bool
    private let icon = NSImageView()
    private let arrow = NSImageView()

    /// Without `showsArrow` the menu is there all the same, for those who know.
    init(_ symbol: Symbol, name: String, menu: (() -> NSMenu)? = nil, showsArrow: Bool = false, onPress: @escaping () -> Void) {
        self.symbol = symbol
        menuToShow = menu
        hasArrow = showsArrow && menu != nil
        super.init(.text(""), label: name, kind: .toggle, isWide: true, onPress: onPress)
        icon.symbolConfiguration = .init(pointSize: BarButton.side * 0.48, weight: .medium)
        arrow.image = NSImage(systemSymbolName: "chevron.down", accessibilityDescription: nil)
        arrow.symbolConfiguration = .init(pointSize: 7, weight: .bold)
        arrow.contentTintColor = .white.withAlphaComponent(0.76)
        for view in [icon, arrow] { view.setAccessibilityElement(false) }
        for view in hasArrow ? [icon, arrow] : [icon] {
            view.translatesAutoresizingMaskIntoConstraints = false
            addSubview(view)
            view.centerYAnchor.constraint(equalTo: centerYAnchor).isActive = true
        }
        icon.centerXAnchor.constraint(equalTo: leadingAnchor, constant: BarButton.side / 2).isActive = true
        if hasArrow { arrow.centerXAnchor.constraint(equalTo: trailingAnchor, constant: -Self.arrowWidth / 2 - 2).isActive = true }
        if menu != nil {
            setAccessibilityCustomActions([NSAccessibilityCustomAction(name: L("record.options")) { [weak self] in
                self?.openMenu()
                return true
            }])
        }
        showSymbol()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var intrinsicContentSize: NSSize { NSSize(width: BarButton.side + (hasArrow ? Self.arrowWidth : 0), height: BarButton.side) }

    /// What is on is told by the symbol alone, not by the color behind it.
    override func tell(isOn: Bool) { super.tell(isOn: self.isOn) }

    /// The pictures are views of their own, and none of them wants the mouse.
    override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }

    override func mouseDown(with event: NSEvent) {
        guard isEnabled else { return }
        let isOnArrow = hasArrow && convert(event.locationInWindow, from: nil).x > BarButton.side - 2
        if menuToShow != nil, isOnArrow || event.modifierFlags.contains(.control) { openMenu() } else { super.mouseDown(with: event) }
    }

    override func rightMouseDown(with event: NSEvent) { if isEnabled { openMenu() } }

    override func keyDown(with event: NSEvent) {
        if Int(event.keyCode) == KeyCode.down, menuToShow != nil { openMenu() } else { super.keyDown(with: event) }
    }

    private func openMenu() { menuToShow?().popUp(positioning: nil, at: CGPoint(x: 0, y: isFlipped ? bounds.maxY + 6 : -6), in: self) }

    private func showSymbol() {
        icon.contentTintColor = .white.withAlphaComponent(isOn || AccessOptions.current.isContrasting ? 0.96 : 0.76)
        guard !isOn else { return icon.image = NSImage(systemSymbolName: symbol.on, accessibilityDescription: nil) }
        icon.image = symbol.off.flatMap { NSImage(systemSymbolName: $0, accessibilityDescription: nil) } ?? Self.crossedOut(symbol.on)
    }

    /// In the way the system does it: a line from the upper left with some air next to it.
    private static func crossedOut(_ name: String) -> NSImage? {
        let configuration = NSImage.SymbolConfiguration(pointSize: BarButton.side * 0.48, weight: .medium)
        guard let picture = NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(configuration) else { return nil }
        let image = NSImage(size: picture.size, flipped: false) { area in
            picture.draw(in: area)
            let side = min(area.width, area.height), line = NSBezierPath()
            line.move(to: CGPoint(x: area.midX - side / 2 + 1, y: area.midY + side / 2 - 1))
            line.line(to: CGPoint(x: area.midX + side / 2 - 1, y: area.midY - side / 2 + 1))
            line.lineCapStyle = .round
            NSColor.black.setStroke()
            for (width, operation) in [(4.2, NSCompositingOperation.destinationOut), (1.5, .sourceOver)] {
                NSGraphicsContext.current?.compositingOperation = operation
                line.lineWidth = width
                line.stroke()
            }
            return true
        }
        image.isTemplate = true
        return image
    }
}
