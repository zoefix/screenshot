import AppKit
import ScreenshotKit

/// Shows recognized text next to where it was found. Everything in it can be selected and corrected.
final class TextPanel: NSPanel {
    enum State {
        case reading, waiting, nothing, failed
        case found(text: String, codes: [FoundCode])
    }

    var onClose: (() -> Void)?
    var onCopy: ((String) -> Void)?

    private static let width: CGFloat = 380
    private static let tallest: CGFloat = 340

    private let selection: CGRect
    private let heading = NSTextField.plain(size: 13, weight: .semibold)
    private let spinner = NSProgressIndicator()
    private let text = NSTextView()
    private let scroll = NSScrollView()
    private let codes = NSStackView()
    private let copyButton = NSButton()
    private let stack = NSStackView()
    private lazy var textHeight = scroll.heightAnchor.constraint(equalToConstant: 60)

    /// `selection` is in desktop points.
    init(beside selection: CGRect) {
        self.selection = selection
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = .floating
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        build()
        show(.reading)
    }

    override var canBecomeKey: Bool { true }

    func present() {
        place()
        alphaValue = 0
        makeKeyAndOrderFront(nil)
        NSAnimationContext.runAnimationGroup { $0.duration = 0.16; animator().alphaValue = 1 }
    }

    func dismiss() {
        spinner.stopAnimation(nil)
        orderOut(nil)
        contentView = nil
        close()
    }

    func show(_ state: State) {
        let isBusy: Bool
        switch state {
        case .reading: (heading.stringValue, isBusy) = (L("read.reading"), true)
        case .waiting: (heading.stringValue, isBusy) = (L("read.waiting"), true)
        case .nothing: (heading.stringValue, isBusy) = (L("read.nothing"), false)
        case .failed: (heading.stringValue, isBusy) = (L("read.failed"), false)
        case .found(let found, let list):
            (heading.stringValue, isBusy) = (L("read.copied"), false)
            show(found, list)
        }
        spinner.isHidden = !isBusy
        if isBusy { spinner.startAnimation(nil) } else { spinner.stopAnimation(nil) }
        resize()
        if case .reading = state { return }
        NSAccessibility.post(element: self, notification: .announcementRequested, userInfo: [.announcement: heading.stringValue])
    }

    // MARK: Contents

    private func show(_ found: String, _ list: [FoundCode]) {
        text.string = found
        scroll.isHidden = found.isEmpty
        copyButton.isHidden = found.isEmpty
        if !found.isEmpty, let layout = text.layoutManager, let container = text.textContainer {
            layout.ensureLayout(for: container)
            textHeight.constant = min(Self.tallest, ceil(layout.usedRect(for: container).height) + 8)
        }
        codes.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for code in list.prefix(4) {
            let row = CodeRow(code) { [weak self] in self?.onCopy?($0) }
            codes.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: codes.widthAnchor).isActive = true
        }
        codes.isHidden = list.isEmpty
        makeFirstResponder(found.isEmpty ? nil : text)
    }

    private func build() {
        heading.maximumNumberOfLines = 2
        heading.lineBreakMode = .byWordWrapping
        heading.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        spinner.style = .spinning
        spinner.controlSize = .small
        let close = NSButton(
            image: NSImage(systemSymbolName: "xmark", accessibilityDescription: L("action.close")) ?? NSImage(), target: self,
            action: #selector(closePanel))
        close.isBordered = false
        close.contentTintColor = .secondaryLabelColor
        let header = NSStackView(views: [spinner, heading, NSView(), close])
        header.spacing = 8

        text.isRichText = false
        text.allowsUndo = true
        text.drawsBackground = false
        text.font = .systemFont(ofSize: 13)
        text.textContainerInset = CGSize(width: 0, height: 4)
        text.autoresizingMask = .width
        text.isAutomaticQuoteSubstitutionEnabled = false
        text.isAutomaticDashSubstitutionEnabled = false
        text.textContainer?.widthTracksTextView = true
        text.textContainer?.lineFragmentPadding = 0
        text.frame.size.width = Self.width - 32
        scroll.documentView = text
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.isHidden = true
        textHeight.isActive = true

        copyButton.title = L("action.copy")
        copyButton.bezelStyle = .glass
        copyButton.controlSize = .large
        copyButton.keyEquivalent = "\r"
        copyButton.target = self
        copyButton.action = #selector(copyText)
        copyButton.isHidden = true
        codes.orientation = .vertical
        codes.alignment = .leading
        codes.spacing = 8
        codes.isHidden = true

        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 10
        for view in [header, scroll, codes, copyButton] { stack.addArrangedSubview(view) }
        for view in [header, scroll, codes] { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        stack.widthAnchor.constraint(equalToConstant: Self.width - 32).isActive = true
        contentView = GlassView(stack, insets: NSEdgeInsets(top: 14, left: 16, bottom: 14, right: 16), cornerRadius: 20, isDark: true)
    }

    private func resize() {
        guard let contentView else { return }
        let size = contentView.fittingSize
        setFrame(CGRect(x: frame.minX, y: frame.maxY - size.height, width: size.width, height: size.height), display: true)
        if isVisible { keepOnScreen() }
    }

    /// Right of the selection, left of it, or in the middle of it when there is no room on either side.
    private func place() {
        let area = Desktop.flipped(selection), size = frame.size
        guard let screen = Desktop.screen(at: CGPoint(x: selection.midX, y: selection.midY)) else { return }
        let limits = screen.visibleFrame.insetBy(dx: 12, dy: 12)
        let x = area.maxX + 16 + size.width <= limits.maxX ? area.maxX + 16
            : area.minX - 16 - size.width >= limits.minX ? area.minX - 16 - size.width : area.midX - size.width / 2
        setFrameOrigin(CGPoint(x: x.rounded(), y: area.maxY - size.height))
        keepOnScreen()
    }

    private func keepOnScreen() {
        guard let limits = (screen ?? .main)?.visibleFrame.insetBy(dx: 12, dy: 12) else { return }
        setFrameOrigin(CGPoint(
            x: frame.minX.clamped(limits.minX, limits.maxX - frame.width), y: frame.minY.clamped(limits.minY, limits.maxY - frame.height)))
    }

    // MARK: Actions

    override func cancelOperation(_ sender: Any?) { onClose?() }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.modifierFlags.contains(.command) else { return super.performKeyEquivalent(with: event) }
        switch event.charactersIgnoringModifiers {
        case "c": copyText()
        case "a": text.selectAll(nil)
        case "w": onClose?()
        case "x": text.cut(nil)
        case "v": text.pasteAsPlainText(nil)
        case "z": text.undoManager?.undo()
        default: return super.performKeyEquivalent(with: event)
        }
        return true
    }

    @objc private func closePanel() { onClose?() }

    /// What is selected, or everything.
    @objc private func copyText() {
        let range = text.selectedRange()
        onCopy?(range.length > 0 ? (text.string as NSString).substring(with: range) : text.string)
        heading.stringValue = L("read.copied")
    }
}

/// The content of a code. A link opens only after the user has seen where it leads.
private final class CodeRow: NSStackView {
    private let code: FoundCode
    private let onCopy: (String) -> Void

    init(_ code: FoundCode, onCopy: @escaping (String) -> Void) {
        self.code = code
        self.onCopy = onCopy
        super.init(frame: .zero)
        spacing = 8
        distribution = .fill
        let icon = NSImageView(image: NSImage(systemSymbolName: code.isQR ? "qrcode" : "barcode", accessibilityDescription: nil) ?? NSImage())
        icon.setContentHuggingPriority(.required, for: .horizontal)
        let label = NSTextField.plain(size: 12.5)
        label.stringValue = code.text
        label.isSelectable = true
        label.lineBreakMode = .byTruncatingMiddle
        label.toolTip = code.text
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        label.setContentHuggingPriority(.defaultLow, for: .horizontal)
        for view in [icon, label] { addArrangedSubview(view) }
        if link != nil { addArrangedSubview(button(L("read.open"), #selector(open))) }
        addArrangedSubview(button(L("action.copy"), #selector(copyCode)))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Only web pages: other schemes can make apps do things.
    private var link: URL? {
        guard let url = URL(string: code.text), let scheme = url.scheme?.lowercased(), ["http", "https"].contains(scheme), url.host() != nil
        else { return nil }
        return url
    }

    private func button(_ title: String, _ action: Selector) -> NSButton {
        let button = NSButton(title: title, target: self, action: action)
        button.controlSize = .small
        return button
    }

    @objc private func open() { if let link { NSWorkspace.shared.open(link) } }
    @objc private func copyCode() { onCopy(code.text) }
}
