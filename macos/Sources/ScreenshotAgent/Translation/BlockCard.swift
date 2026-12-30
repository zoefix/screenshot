import AppKit
import ScreenshotKit

/// Everything about one block, next to it: the original, the translation, which can be changed, and what else can be done
/// with it.
final class BlockCard: NSPanel {
    struct Content: Equatable {
        var original: String
        var translation: String
        /// The picture shows the original of this block.
        var isRestored = false
    }

    /// The identifier of the block.
    let id: Int
    /// Gets the words that the user wants to have in the picture.
    var onWrite: ((String) -> Void)?
    var onLeave: (() -> Void)?
    var onCopy: ((String) -> Void)?
    var onRestore: ((Bool) -> Void)?
    /// Returns whether there was room for the word.
    var onLearn: ((Glossary.Entry) -> Bool)?
    /// What is meant for the whole picture.
    var onCommand: ((TranslationCommand) -> Void)?

    /// The words are on their way into the picture.
    var isWriting = false { didSet { refresh() } }

    private static let width: CGFloat = 320
    private static let inset: CGFloat = 14

    private var content: Content
    private let original: CardText
    private let translation: CardText
    private let writeButton = CardButton(L("translate.card.write"), standsOut: true)
    private let restoreButton = CardButton(L("translate.card.original"), symbol: "eye")
    private let glossaryButton = CardButton(L("translation.glossary"), symbol: "character.book.closed")
    private let glossary = GlossaryRow(width: BlockCard.width - 2 * BlockCard.inset)
    private let stack = NSStackView()
    /// The end of the display, counted from the bottom as windows do.
    private var lowest = -CGFloat.greatestFiniteMagnitude

    init(_ id: Int, _ content: Content, level: NSWindow.Level) {
        self.id = id
        self.content = content
        let room = Self.width - 2 * Self.inset
        original = CardText(size: 11.5, color: .white.withAlphaComponent(0.8), width: room - 30, tallest: 92, isEditable: false)
        translation = CardText(
            size: 13.5, color: .white, width: room - 30, tallest: 150, inset: CGSize(width: 9, height: 7), isEditable: true)
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        behaveAsTranslation()
        self.level = level
        hasShadow = true
        autorecalculatesKeyViewLoop = true
        // This app is never the active one.
        allowsToolTipsWhenApplicationIsInactive = true
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityLabel(L("translate.card"))
        build()
        original.string = content.original
        translation.string = content.translation
        refresh()
        resize()
    }

    override var canBecomeKey: Bool { true }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    /// What the user has typed, if that is anything new.
    var changedText: String? { translation.string == content.translation ? nil : translation.string }

    /// New words for the same block. What the user is typing right now is more important than those.
    func update(_ new: Content) {
        let isTyping = changedText != nil
        content = new
        if !isTyping { translation.string = new.translation }
        refresh()
        resize()
    }

    /// Ready for typing at once.
    func appear() {
        translation.focus()
        alphaValue = 0
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.14
            animator().alphaValue = 1
        }
    }

    // MARK: Building

    private func build() {
        original.name(L("translate.original"))
        translation.name(L("translate.translation"))
        translation.onReturn = { [weak self] in self?.write() }
        translation.onChange = { [weak self] in
            self?.refresh()
            self?.resize()
        }
        for text in [original, translation] { text.onEscape = { [weak self] in self?.onLeave?() } }
        let plate = NSView()
        plate.wantsLayer = true
        plate.layer?.backgroundColor = CGColor(gray: 1, alpha: 0.1)
        plate.layer?.cornerRadius = 9
        plate.layer?.cornerCurve = .continuous
        plate.layer?.borderColor = CGColor(gray: 1, alpha: 0.7)
        plate.layer?.borderWidth = AccessOptions.current.isContrasting ? 1 : 0
        translation.translatesAutoresizingMaskIntoConstraints = false
        plate.addSubview(translation)
        NSLayoutConstraint.activate([
            translation.topAnchor.constraint(equalTo: plate.topAnchor), translation.bottomAnchor.constraint(equalTo: plate.bottomAnchor),
            translation.leadingAnchor.constraint(equalTo: plate.leadingAnchor), translation.trailingAnchor.constraint(equalTo: plate.trailingAnchor),
        ])

        writeButton.onPress = { [weak self] in self?.write() }
        restoreButton.setButtonType(.pushOnPushOff)
        restoreButton.onPress = { [weak self] in if let self { onRestore?(!content.isRestored) } }
        glossaryButton.setButtonType(.pushOnPushOff)
        glossaryButton.onPress = { [weak self] in self?.toggleGlossary() }
        glossary.isHidden = true
        glossary.onEscape = { [weak self] in self?.onLeave?() }
        glossary.onAdd = { [weak self] in self?.learn($0) ?? false }

        let buttons = NSStackView(views: [restoreButton, glossaryButton, NSView(), writeButton])
        buttons.spacing = 6
        let texts = [
            row(original, L("translate.card.copyOriginal")) { [weak self] in self?.content.original },
            row(plate, L("translate.card.copyTranslation")) { [weak self] in self?.translation.string },
        ]
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 10
        for view in texts + [buttons, glossary] {
            stack.addArrangedSubview(view)
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        stack.widthAnchor.constraint(equalToConstant: Self.width - 2 * Self.inset).isActive = true
        contentView = GlassView(
            stack, insets: NSEdgeInsets(top: Self.inset, left: Self.inset, bottom: Self.inset - 2, right: Self.inset), cornerRadius: 18, isDark: true)
    }

    /// A text with a button that copies it.
    private func row(_ text: NSView, _ name: String, _ words: @escaping () -> String?) -> NSView {
        let copy = BarButton(.symbol("doc.on.doc"), label: name, side: 24, confirms: true) { [weak self] in
            if let words = words() { self?.onCopy?(words) }
        }
        copy.toolTip = name
        let row = NSStackView(views: [text, copy])
        row.spacing = 6
        row.alignment = .top
        return row
    }

    // MARK: State

    private func refresh() {
        writeButton.isEnabled = changedText != nil && !isWriting
        restoreButton.state = content.isRestored ? .on : .off
        restoreButton.isEnabled = content.original != content.translation
        glossaryButton.state = glossary.isHidden ? .off : .on
    }

    /// The card stays until the words are in the picture, because that may fail.
    private func write() {
        guard let text = changedText else { return onLeave?() ?? () }
        isWriting = true
        onWrite?(text)
    }

    private func learn(_ entry: Glossary.Entry) -> Bool {
        guard onLearn?(entry) == true else { return false }
        toggleGlossary()
        return true
    }

    /// Offers the word that is selected in the original, or all of it if that is short enough.
    private func toggleGlossary() {
        glossary.isHidden.toggle()
        if !glossary.isHidden {
            let word = original.selection ?? (content.original.count <= Glossary.longest ? content.original : "")
            glossary.begin(word, translation: translation.selection ?? "")
        } else {
            translation.focus()
        }
        refresh()
        resize()
    }

    /// Grows downwards from its upper edge, and up again where the screen ends.
    private func resize() {
        guard let contentView else { return }
        let size = contentView.fittingSize
        guard size != frame.size else { return }
        setFrame(CGRect(x: frame.minX, y: max(frame.maxY - size.height, lowest), width: size.width, height: size.height), display: true)
    }

    /// `limits` is the part of the display that is free, both in desktop points.
    func place(beside area: CGRect, in limits: CGRect) {
        let size = frame.size
        lowest = Desktop.flipped(limits).minY + Placement.margin
        setFrame(Desktop.flipped(CGRect(origin: Placement.beside(area, size: size, in: limits), size: size)), display: true)
    }

    // MARK: Keyboard

    override func cancelOperation(_ sender: Any?) { onLeave?() }

    /// There is no edit menu that would do these.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, event.modifierFlags.contains(.command) else { return super.performKeyEquivalent(with: event) }
        let text = firstResponder as? NSTextView, isShifted = event.modifierFlags.contains(.shift)
        switch event.charactersIgnoringModifiers?.lowercased() {
        case "c" where !isShifted && text.map({ $0.selectedRange().length > 0 }) == true: text?.copy(nil)
        case "x": text?.cut(nil)
        case "v": text?.pasteAsPlainText(nil)
        case "a": text?.selectAll(nil)
        case "z": if isShifted { text?.undoManager?.redo() } else { text?.undoManager?.undo() }
        case "w": onLeave?()
        default:
            guard let command = TranslationCommand(event) else { return super.performKeyEquivalent(with: event) }
            onCommand?(command)
        }
        return true
    }
}
