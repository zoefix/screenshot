import AppKit
import ScreenshotKit

/// The size of the selection, which can be typed, and the style its image will have, which changes with a click.
final class SizeBadge: NSView, NSTextFieldDelegate {
    var onStyle: (() -> Void)?
    var onSize: ((SizeInput) -> Void)?
    var onDescribe: (((key: String, label: String)?) -> Void)?

    private let size = NSTextField.plain(size: 12, weight: .semibold, digits: true, color: .white)
    private let style = NSTextField.plain(size: 11.5, color: .white.withAlphaComponent(0.76))
    private let row: NSStackView
    private var shownSize = ""
    /// Both words can be pressed, but only the pointer knows.
    private lazy var sizeElement = element(of: size) { [weak self] in self?.type() }
    private lazy var styleElement = element(of: style) { [weak self] in self?.onStyle?() }

    init() {
        row = NSStackView(views: [size, style])
        row.spacing = 8
        super.init(frame: .zero)
        let glass = GlassView(row, insets: NSEdgeInsets(top: 5, left: 11, bottom: 5, right: 11), cornerRadius: 13, isDark: true)
        glass.translatesAutoresizingMaskIntoConstraints = false
        addSubview(glass)
        NSLayoutConstraint.activate([
            glass.topAnchor.constraint(equalTo: topAnchor), glass.bottomAnchor.constraint(equalTo: bottomAnchor),
            glass.leadingAnchor.constraint(equalTo: leadingAnchor), glass.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        size.delegate = self
        size.focusRingType = .none
        size.setAccessibilityLabel(L("selection.size"))
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(L("selection.size"))
        appearance = NSAppearance(named: .darkAqua)
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    var isTyping: Bool { size.currentEditor() != nil }

    /// Without a style it only shows the size, for as long as the area is being drawn.
    func show(_ pixels: CGSize, style name: String?) {
        shownSize = "\(Int(pixels.width)) × \(Int(pixels.height))"
        if !isTyping { size.stringValue = shownSize }
        style.stringValue = name ?? ""
        style.isHidden = name == nil
    }

    // MARK: VoiceOver

    override func accessibilityChildren() -> [Any]? {
        guard !isTyping else { return [size] }
        sizeElement.setAccessibilityLabel(L("selection.size"))
        sizeElement.setAccessibilityValue(shownSize)
        sizeElement.setAccessibilityHelp(L("selection.size.help"))
        guard !style.isHidden else { return [sizeElement] }
        styleElement.setAccessibilityLabel(L("action.style"))
        styleElement.setAccessibilityValue(style.stringValue)
        styleElement.setAccessibilityHelp(L("access.key", "F"))
        return [sizeElement, styleElement]
    }

    private func element(of label: NSTextField, onPress: @escaping @MainActor () -> Void) -> DrawnElement {
        let element = DrawnElement(.button, place: { [weak label] in label.map { $0.placeOnScreen($0.bounds) } ?? .zero }, onPress: onPress)
        element.setAccessibilityParent(self)
        return element
    }

    // MARK: Pointer

    override func mouseMoved(with event: NSEvent) {
        guard !style.isHidden else { return }
        let isOnStyle = isOnStyle(event)
        style.textColor = .white.withAlphaComponent(isOnStyle ? 1 : 0.76)
        onDescribe?(isOnStyle ? ("F", L("action.style")) : ("D", L("selection.size.help")))
    }

    override func mouseExited(with event: NSEvent) {
        style.textColor = .white.withAlphaComponent(0.76)
        onDescribe?(nil)
    }

    override func mouseDown(with event: NSEvent) {
        guard !style.isHidden else { return }
        if isOnStyle(event) { onStyle?() } else { type() }
    }

    private func isOnStyle(_ event: NSEvent) -> Bool { convert(event.locationInWindow, from: nil).x > size.convert(size.bounds, to: self).maxX + 3 }

    // MARK: Typing

    /// Only once there is an area that could get another size.
    func type() {
        guard !style.isHidden else { return }
        size.isEditable = true
        window?.makeFirstResponder(size)
        size.currentEditor()?.selectAll(nil)
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy command: Selector) -> Bool {
        switch command {
        case #selector(NSResponder.insertNewline(_:)): end(accepting: true)
        case #selector(NSResponder.cancelOperation(_:)): end(accepting: false)
        default: return false
        }
        return true
    }

    func controlTextDidEndEditing(_ notification: Notification) { size.isEditable = false }

    private func end(accepting: Bool) {
        let typed = size.stringValue, owner = superview
        size.isEditable = false
        size.stringValue = shownSize
        window?.makeFirstResponder(owner)
        guard accepting, typed != shownSize else { return }
        if let input = SizeInput(typed) { return onSize?(input) ?? () }
        NSSound.beep()
        Announcement.say(L("selection.size.help"))
    }
}

/// What people type for a size: `1280x720` in pixels, or `16:9` for the proportions.
nonisolated enum SizeInput: Equatable {
    case pixels(width: Int, height: Int)
    case ratio(width: Int, height: Int)

    init?(_ text: String) {
        guard let match = text.wholeMatch(of: /\s*(\d{1,5})\s*([x×*,: ])\s*(\d{1,5})\s*/.ignoresCase()),
              let width = Int(match.1), let height = Int(match.3), width > 0, height > 0 else { return nil }
        self = match.2 == ":" ? .ratio(width: width, height: height) : .pixels(width: width, height: height)
    }

    /// The new size of an area in points; proportions keep its width.
    func size(for area: CGSize, scale: CGFloat) -> CGSize {
        switch self {
        case .pixels(let width, let height): CGSize(width: CGFloat(width) / scale, height: CGFloat(height) / scale)
        case .ratio(let width, let height):
            CGSize(width: area.width, height: (area.width * CGFloat(height) / CGFloat(width) * scale).rounded() / scale)
        }
    }
}
