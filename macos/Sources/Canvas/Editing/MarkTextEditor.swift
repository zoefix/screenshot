import AppKit
import ScreenshotCore

/// Lies exactly above the text of a mark while the user types it.
final class MarkTextEditor: NSTextView, NSTextViewDelegate {
    var onTyped: ((String) -> Void)?
    var onEnd: (() -> Void)?

    private static let caretRoom: CGFloat = 3
    private let alignmentOfMark: MarkAlignment

    init(text: String, size: CGFloat, color: UInt32, alignment: MarkAlignment) {
        alignmentOfMark = alignment
        let storage = NSTextStorage(), layout = NSLayoutManager()
        let container = NSTextContainer(size: CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude))
        storage.addLayoutManager(layout)
        layout.addTextContainer(container)
        container.lineFragmentPadding = 0
        container.widthTracksTextView = alignment != .leading
        super.init(frame: .zero, textContainer: container)
        let attributes = TextDrawing.attributes(size: size, color: color, alignment: alignment)
        typingAttributes = attributes
        font = attributes[.font] as? NSFont
        defaultParagraphStyle = attributes[.paragraphStyle] as? NSParagraphStyle
        textColor = attributes[.foregroundColor] as? NSColor
        insertionPointColor = .controlAccentColor
        self.alignment = alignment.system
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
        delegate = self
        setAccessibilityLabel(MarkTool.text.name)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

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
