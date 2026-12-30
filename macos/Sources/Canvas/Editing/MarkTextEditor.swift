import AppKit
import ScreenshotCore

/// Lies exactly above the text of a mark while the user types it.
final class MarkTextEditor: NSTextView, NSTextViewDelegate {
    var onTyped: ((String) -> Void)?
    var onEnd: (() -> Void)?

    private static let caretRoom: CGFloat = 3
    private var alignmentOfMark: MarkAlignment
    private var look: (size: CGFloat, color: UInt32)

    init(text: String, size: CGFloat, color: UInt32, alignment: MarkAlignment) {
        alignmentOfMark = alignment
        look = (size, color)
        let storage = NSTextStorage(), layout = NSLayoutManager()
        let container = NSTextContainer(size: CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude))
        storage.addLayoutManager(layout)
        layout.addTextContainer(container)
        container.lineFragmentPadding = 0
        container.widthTracksTextView = alignment != .leading
        super.init(frame: .zero, textContainer: container)
        insertionPointColor = .controlAccentColor
        textContainerInset = .zero
        drawsBackground = false
        isRichText = false
        allowsUndo = true
        isVerticallyResizable = false
        isHorizontallyResizable = false
        isAutomaticQuoteSubstitutionEnabled = false
        isAutomaticDashSubstitutionEnabled = false
        isAutomaticTextReplacementEnabled = false
        isAutomaticSpellingCorrectionEnabled = false
        isContinuousSpellCheckingEnabled = false
        string = text
        apply()
        delegate = self
        setAccessibilityLabel(MarkTool.text.name)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// The style of the mark may change while its text is being typed.
    func show(size: CGFloat, color: UInt32, alignment: MarkAlignment) {
        guard size != look.size || color != look.color || alignment != alignmentOfMark else { return }
        look = (size, color)
        alignmentOfMark = alignment
        textContainer?.widthTracksTextView = alignment != .leading
        if alignment == .leading { textContainer?.size = CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude) }
        apply()
    }

    private func apply() {
        let attributes = TextDrawing.attributes(size: look.size, color: look.color, alignment: alignmentOfMark)
        typingAttributes = attributes
        font = attributes[.font] as? NSFont
        defaultParagraphStyle = attributes[.paragraphStyle] as? NSParagraphStyle
        textColor = attributes[.foregroundColor] as? NSColor
        self.alignment = alignmentOfMark.system
    }

    /// `area` is that of the text in the view. The caret needs a little more room than the text itself.
    func place(at area: CGRect) {
        let room = Self.caretRoom
        frame = switch alignmentOfMark {
        case .leading: CGRect(x: area.minX, y: area.minY, width: max(area.width, 4) + room, height: area.height)
        case .center: area.insetBy(dx: -room, dy: 0)
        case .trailing: CGRect(x: area.minX - room, y: area.minY, width: area.width + room, height: area.height)
        }
    }

    func textDidChange(_ notification: Notification) { onTyped?(string) }

    /// Escape ends typing, and so does Command-Return. Return alone begins a new line.
    override func cancelOperation(_ sender: Any?) { onEnd?() }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.modifierFlags.contains(.command), window?.firstResponder === self else { return super.performKeyEquivalent(with: event) }
        switch (event.keyCode, event.charactersIgnoringModifiers?.lowercased()) {
        case (36, _), (76, _): onEnd?()
        // There is no edit menu that would do these.
        case (_, "a"): selectAll(nil)
        case (_, "c"): copy(nil)
        case (_, "x"): cut(nil)
        case (_, "v"): pasteAsPlainText(nil)
        case (_, "z"): if event.modifierFlags.contains(.shift) { undoManager?.redo() } else { undoManager?.undo() }
        default: return super.performKeyEquivalent(with: event)
        }
        return true
    }
}
