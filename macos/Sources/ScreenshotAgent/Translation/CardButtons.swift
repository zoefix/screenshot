import AppKit
import ScreenshotKit

/// A small button of the system in a card. It works at the first click, although the card may not have the keyboard.
final class CardButton: NSButton {
    var onPress: (() -> Void)?

    /// One that `standsOut` has the color of what Return does.
    init(_ title: String, symbol: String? = nil, standsOut: Bool = false) {
        super.init(frame: .zero)
        self.title = title
        image = symbol.flatMap { NSImage(systemSymbolName: $0, accessibilityDescription: nil) }
        imagePosition = symbol == nil ? .noImage : .imageLeading
        bezelStyle = .push
        if standsOut { bezelColor = .controlAccentColor }
        controlSize = .small
        font = .systemFont(ofSize: NSFont.systemFontSize(for: .small))
        target = self
        action = #selector(press)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    @objc private func press() { onPress?() }
}

/// How a word is to be translated from now on. Without a translation it stays as it is.
final class GlossaryRow: NSStackView {
    /// Returns whether there was room for it.
    var onAdd: ((Glossary.Entry) -> Bool)?
    var onEscape: (() -> Void)?

    private let word = GlossaryRow.field(L("translation.glossary.word"))
    private let translation = GlossaryRow.field(L("translation.glossary.translation"))
    private let note = NSTextField.plain(size: 11, color: .white.withAlphaComponent(0.8))
    private let button = CardButton(L("translation.glossary.add"))

    init(width: CGFloat) {
        super.init(frame: .zero)
        orientation = .vertical
        alignment = .leading
        spacing = 6
        let arrow = NSTextField.plain(size: 12, color: .white.withAlphaComponent(0.76))
        arrow.stringValue = "→"
        arrow.setAccessibilityElement(false)
        let fields = NSStackView(views: [word, arrow, translation, button])
        fields.spacing = 6
        word.widthAnchor.constraint(equalTo: translation.widthAnchor).isActive = true
        note.stringValue = L("translation.glossary.note")
        note.maximumNumberOfLines = 3
        note.lineBreakMode = .byWordWrapping
        note.preferredMaxLayoutWidth = width
        for view in [fields, note] as [NSView] { addArrangedSubview(view) }
        fields.widthAnchor.constraint(equalTo: widthAnchor).isActive = true
        for field in [word, translation] { field.delegate = self }
        button.onPress = { [weak self] in self?.add() }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    private static func field(_ placeholder: String) -> NSTextField {
        let field = NSTextField(string: "")
        field.placeholderString = placeholder
        field.setAccessibilityLabel(placeholder)
        field.controlSize = .small
        field.font = .systemFont(ofSize: NSFont.systemFontSize(for: .small))
        field.cell?.isScrollable = true
        field.cell?.usesSingleLineMode = true
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        return field
    }

    func begin(_ text: String, translation words: String) {
        word.stringValue = text
        translation.stringValue = words
        note.stringValue = L("translation.glossary.note")
        button.isEnabled = !text.isEmpty
        window?.makeFirstResponder(text.isEmpty ? word : translation)
    }

    /// The glossary itself takes care of empty translations.
    private func add() {
        let entry = Glossary.Entry(word: word.stringValue, translation: translation.stringValue)
        guard onAdd?(entry) != true else { return }
        note.stringValue = L("translate.glossary.full", Glossary.limit)
        Announcement.say(note.stringValue)
    }
}

extension GlossaryRow: NSTextFieldDelegate {
    func controlTextDidChange(_ notification: Notification) {
        button.isEnabled = !word.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy command: Selector) -> Bool {
        switch command {
        case #selector(NSResponder.insertNewline(_:)): if button.isEnabled { add() }
        case #selector(NSResponder.cancelOperation(_:)): onEscape?()
        default: return false
        }
        return true
    }
}
