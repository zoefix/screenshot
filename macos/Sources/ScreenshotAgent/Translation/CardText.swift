import AppKit

/// A text in a card, as high as it has to be up to a limit. Beyond that it scrolls.
final class CardText: NSScrollView {
    var onReturn: (() -> Void)?
    var onEscape: (() -> Void)?
    var onChange: (() -> Void)?

    private let view = CardTextView(usingTextLayoutManager: false)
    private let width: CGFloat
    private let tallest: CGFloat
    private let inset: CGSize
    private lazy var height = heightAnchor.constraint(equalToConstant: 20)

    init(size: CGFloat, color: NSColor, width: CGFloat, tallest: CGFloat, inset: CGSize = .zero, isEditable: Bool) {
        self.width = width
        self.tallest = tallest
        self.inset = inset
        super.init(frame: .zero)
        view.font = .systemFont(ofSize: size)
        view.textColor = color
        view.isEditable = isEditable
        view.isSelectable = true
        view.isRichText = false
        view.allowsUndo = isEditable
        view.drawsBackground = false
        view.textContainerInset = inset
        view.textContainer?.lineFragmentPadding = 0
        // The height is asked for before the view has ever been laid out, and would be that of one endless line.
        view.textContainer?.widthTracksTextView = false
        view.textContainer?.size = CGSize(width: width - 2 * inset.width, height: .greatestFiniteMagnitude)
        view.isAutomaticQuoteSubstitutionEnabled = false
        view.isAutomaticDashSubstitutionEnabled = false
        view.isAutomaticSpellingCorrectionEnabled = false
        view.isContinuousSpellCheckingEnabled = false
        view.maxSize = CGSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        view.isVerticallyResizable = true
        view.frame = CGRect(x: 0, y: 0, width: width, height: 20)
        view.owner = self
        view.delegate = self
        documentView = view
        drawsBackground = false
        hasVerticalScroller = true
        autohidesScrollers = true
        // The other kind would take away from the width that the text was set for.
        scrollerStyle = .overlay
        verticalScrollElasticity = .none
        widthAnchor.constraint(equalToConstant: width).isActive = true
        height.isActive = true
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    var string: String {
        get { view.string }
        set {
            if newValue != view.string {
                view.string = newValue
                // What there is to undo has its place in the text before, which may be beyond the end of this one.
                view.undoManager?.removeAllActions()
            }
            fit()
        }
    }

    /// What is selected, or nil.
    var selection: String? {
        let range = view.selectedRange()
        return range.length > 0 ? (view.string as NSString).substring(with: range) : nil
    }

    /// Puts the caret behind the last letter.
    func focus() {
        window?.makeFirstResponder(view)
        view.setSelectedRange(NSRange(location: (view.string as NSString).length, length: 0))
    }

    func name(_ name: String) { view.setAccessibilityLabel(name) }

    private func fit() {
        guard let layout = view.layoutManager, let container = view.textContainer else { return }
        layout.ensureLayout(for: container)
        let line = view.font.map { layout.defaultLineHeight(for: $0) } ?? 0
        let needed = ceil(max(layout.usedRect(for: container).height, line)) + 2 * inset.height
        view.frame.size = CGSize(width: width, height: needed)
        height.constant = min(needed, tallest)
    }
}

extension CardText: NSTextViewDelegate {
    func textDidChange(_ notification: Notification) {
        fit()
        onChange?()
    }
}

private final class CardTextView: NSTextView {
    weak var owner: CardText?

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func insertNewline(_ sender: Any?) { owner?.onReturn?() }
    override func cancelOperation(_ sender: Any?) { owner?.onEscape?() }
    // To the next control. Nobody needs tabs in here.
    override func insertTab(_ sender: Any?) { window?.selectNextKeyView(sender) }
    override func insertBacktab(_ sender: Any?) { window?.selectPreviousKeyView(sender) }
}
