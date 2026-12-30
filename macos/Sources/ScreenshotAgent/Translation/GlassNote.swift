import AppKit

/// A few words on a small piece of glass that the pointer goes through.
final class GlassNote: NSPanel {
    init(_ content: NSView, level: NSWindow.Level) {
        let glass = GlassView(content, insets: NSEdgeInsets(top: 5, left: 10, bottom: 5, right: 10), cornerRadius: 13, isDark: true)
        super.init(
            contentRect: CGRect(origin: .zero, size: glass.fittingSize), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered,
            defer: false)
        behaveAsTranslation()
        self.level = level
        hasShadow = true
        ignoresMouseEvents = true
        contentView = glass
        // VoiceOver knows all of this from the thing that it is about.
        setAccessibilityElement(false)
    }

    override var canBecomeKey: Bool { false }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    /// `corner` is the one on the top left, in desktop points.
    func place(at corner: CGPoint) {
        let origin = CGPoint(x: corner.x.rounded(), y: corner.y.rounded())
        setFrame(Desktop.flipped(CGRect(origin: origin, size: frame.size)), display: true)
    }

    /// Longer words, in as many lines as they need.
    static func words(_ text: String, size: CGFloat, width: CGFloat, lines: Int) -> NSTextField {
        let label = NSTextField.plain(size: size, color: .white.withAlphaComponent(0.94))
        label.stringValue = text
        label.maximumNumberOfLines = lines
        label.lineBreakMode = .byWordWrapping
        label.cell?.truncatesLastVisibleLine = true
        label.preferredMaxLayoutWidth = width
        return label
    }
}
