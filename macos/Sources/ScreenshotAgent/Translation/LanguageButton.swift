import AppKit
import ScreenshotKit

/// From which language into which one. Opens the menu with all of them.
final class LanguageButton: WordButton {
    private let makeMenu: () -> NSMenu
    private var languages: (source: String?, target: String) = (nil, "")
    /// Leaves out the first language where there is little room.
    var isShort = false { didSet { if isShort != oldValue { showLanguages() } } }

    init(_ makeMenu: @escaping () -> NSMenu) {
        self.makeMenu = makeMenu
        super.init(padding: 11)
        image = NSImage(systemSymbolName: "chevron.up.chevron.down", accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 9, weight: .bold))
        imagePosition = .imageTrailing
        setAccessibilityRole(.popUpButton)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// The names of the languages. Nobody knows the first one before the picture was read.
    func show(_ source: String?, _ target: String) {
        guard source != languages.source || target != languages.target else { return }
        languages = (source, target)
        showLanguages()
    }

    private func showLanguages() {
        let words = NSMutableAttributedString()
        if let source = languages.source, !isShort {
            words.append(Self.words(source, opacity: 0.74))
            words.append(Self.words("  →  ", opacity: 0.6))
        }
        words.append(Self.words(languages.target))
        show(words, name: L("translate.languages", languages.source ?? L("translate.source.unknown"), languages.target))
    }

    func open() {
        makeMenu().popUp(positioning: nil, at: CGPoint(x: 0, y: isFlipped ? bounds.maxY + 6 : -6), in: self)
    }

    override func mouseDown(with event: NSEvent) { open() }

    override func accessibilityPerformPress() -> Bool {
        open()
        return true
    }
}
