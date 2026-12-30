import AppKit
import ScreenshotKit

/// What to see, who has translated it, and what to do with it, in four pieces of glass.
final class TranslationBar: NSView {
    struct State: Equatable {
        var mode = TranslationMode.translation
        var status = TranslationStatus.reading
        /// The names of the languages. The first one is not known before the picture was read.
        var source: String?
        var target = ""
        /// There are translations, so there is something to copy, to save and to pin.
        var hasPicture = false
        var hasText = false
    }

    /// Keys and what they do. Without a key it is only a text.
    typealias Hints = [(key: String, label: String)]

    var onCommand: ((TranslationCommand) -> Void)?
    var onAction: ((TranslationAction) -> Void)?
    /// About what is under the pointer, or nil.
    var onDescribe: ((Hints?) -> Void)?

    /// How much is left out, from nothing to everything that has a symbol as well.
    private enum Room: CaseIterable { case ample, short, tight }

    private var state = State()
    private let modes = WordSegments(TranslationMode.allCases.map(\.name), keys: TranslationMode.allCases.map { String($0.rawValue) })
    private let status = StatusWords()
    private let languageButton: LanguageButton
    private let row = NSStackView()
    private lazy var textButton = button("doc.on.doc", "⇧⌘C", L("translate.copyText"), .copyText)
    private lazy var pinButton = button("pin", "P", L("selection.pin"), .pin)
    private lazy var saveButton = button("square.and.arrow.down", "S", L("action.save"), .save)
    private lazy var copyButton = ProminentButton(
        symbol: "checkmark", title: L("translate.copyPicture"), key: "⌘C", target: self, action: #selector(copyPicture))

    init(languages: @escaping () -> NSMenu) {
        languageButton = LanguageButton(languages)
        super.init(frame: .zero)
        row.spacing = 8
        let info = NSStackView(views: [status, Hairline(), languageButton])
        info.spacing = 0
        for piece in [group([modes]), group([info]), group([textButton, pinButton, saveButton]), copyButton] as [NSView] {
            row.addArrangedSubview(piece)
        }
        let container = NSGlassEffectContainerView()
        container.spacing = 8
        container.contentView = row
        container.translatesAutoresizingMaskIntoConstraints = false
        addSubview(container)
        NSLayoutConstraint.activate([
            container.topAnchor.constraint(equalTo: topAnchor), container.bottomAnchor.constraint(equalTo: bottomAnchor),
            container.leadingAnchor.constraint(equalTo: leadingAnchor), container.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityRole(.toolbar)
        setAccessibilityLabel(L("translate.toolbar"))
        connect()
        refresh(isAnimated: false)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    private func connect() {
        modes.onChoose = { [weak self] in if let mode = TranslationMode(rawValue: $0 + 1) { self?.onCommand?(.show(mode)) } }
        modes.onDescribe = { [weak self] in self?.onDescribe?($0.flatMap { TranslationMode(rawValue: $0 + 1) }.map(Self.hints)) }
        status.onAction = { [weak self] in self?.onAction?($0) }
        status.onDescribe = { [weak self] in self?.onDescribe?($0.map { [("", $0)] }) }
        languageButton.onFocusChange = { [weak self] in self?.onDescribe?($0 ? [("L", L("translation.target"))] : nil) }
        copyButton.onFocusChange = { [weak self] in
            self?.onDescribe?($0 ? [("⌘C", L("translate.copyPicture")), ("↩", L("translate.copyAndClose"))] : nil)
        }
    }

    private static func hints(for mode: TranslationMode) -> Hints {
        let key: Hints = [(String(mode.rawValue), mode.name)]
        return mode == .original ? key + [("⌥", L("translate.hold"))] : key
    }

    private func button(_ symbol: String, _ key: String, _ name: String, _ command: TranslationCommand) -> BarButton {
        let button = BarButton(.symbol(symbol), label: name, key: key) { [weak self] in self?.onCommand?(command) }
        button.onFocusChange = { [weak self] in self?.onDescribe?($0 ? [(key, name)] : nil) }
        return button
    }

    private func group(_ views: [NSView]) -> NSView {
        let row = NSStackView(views: views)
        row.spacing = 2
        return GlassView(row, insets: NSEdgeInsets(top: 4, left: 4, bottom: 4, right: 4), cornerRadius: BarButton.barHeight / 2, isDark: true)
    }

    @objc private func copyPicture() { onCommand?(.copyPicture) }

    // MARK: State

    func show(_ new: State, isAnimated: Bool) {
        guard new != state else { return }
        state = new
        refresh(isAnimated: isAnimated)
    }

    private func refresh(isAnimated: Bool) {
        modes.choose(state.mode.rawValue - 1, isAnimated: isAnimated)
        status.show(state.status, isAnimated: isAnimated)
        languageButton.show(state.source, state.target)
        for button in [pinButton, saveButton] { button.isEnabled = state.hasPicture }
        copyButton.isEnabled = state.hasPicture
        textButton.isEnabled = state.hasText
    }

    /// Leaves out words until everything fits, those that are only good to know first. Returns the size.
    func fit(into width: CGFloat) -> CGSize {
        var size = CGSize.zero
        for room in Room.allCases {
            languageButton.isShort = room != .ample
            status.isShort = room == .tight
            size = fittingSize
            if size.width <= width { break }
        }
        return size
    }

    func openLanguages() { languageButton.open() }

    /// Says for a moment that something has worked.
    func confirm(_ command: TranslationCommand) {
        switch command {
        case .copyPicture: copyButton.confirm(L("thumbnail.copied"))
        case .copyText: textButton.confirm()
        case .save: saveButton.confirm()
        default: break
        }
    }
}
