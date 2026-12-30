import AppKit
import ScreenshotKit

/// Shows recognized text next to where it was found. The text is on the clipboard already, so the panel leaves the
/// keyboard to whatever the user was doing and goes away by itself, like a thumbnail. A click into the text keeps it, and
/// then everything in it can be selected and corrected.
final class TextPanel: NSPanel {
    enum State {
        case reading, waiting, nothing, failed
        case found(ReadResult)
    }

    private enum Form: Int { case text, layout }

    var onClose: (() -> Void)?
    var onCopy: ((String) -> Void)?

    static let width: CGFloat = 380
    /// Between the selection and the panel.
    static let gap: CGFloat = 16
    private static let tallest: CGFloat = 340

    private let selection: CGRect
    /// How long it stays when nobody touches it.
    private let seconds: Double
    private let heading = NSTextField.plain(size: 13, weight: .semibold)
    private let spinner = NSProgressIndicator()
    private let text = PanelTextView()
    private let scroll = NSScrollView()
    private let codes = NSStackView()
    private let forms = PanelSegments()
    private let footer = NSStackView()
    private let stack = NSStackView()
    private lazy var textHeight = scroll.heightAnchor.constraint(equalToConstant: 60)
    private var result = ReadResult()
    private var leaving: Task<Void, Never>?

    /// `selection` is in desktop points.
    init(beside selection: CGRect, seconds: Double) {
        self.selection = selection
        self.seconds = seconds
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = .floating
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        becomesKeyOnlyIfNeeded = true
        autorecalculatesKeyViewLoop = true
        // This app is never the active one.
        allowsToolTipsWhenApplicationIsInactive = true
        setAccessibilityLabel(L("access.text"))
        build()
        show(.reading)
    }

    override var canBecomeKey: Bool { true }

    func takeKeyboard() {
        makeKeyAndOrderFront(nil)
        if !scroll.isHidden { makeFirstResponder(text) }
    }

    func present() {
        place()
        alphaValue = 0
        orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.16; animator().alphaValue = 1 }
    }

    func dismiss() {
        leaving?.cancel()
        spinner.stopAnimation(nil)
        ignoresMouseEvents = true
        NSAnimationContext.runAnimationGroup { context in
            context.duration = isVisible ? 0.14 : 0
            animator().alphaValue = 0
        } completionHandler: {
            MainActor.assumeIsolated {
                self.contentView = nil
                self.close()
            }
        }
    }

    func show(_ state: State) {
        let isBusy: Bool
        switch state {
        case .reading: (heading.stringValue, isBusy) = (L("read.reading"), true)
        case .waiting: (heading.stringValue, isBusy) = (L("read.waiting"), true)
        case .nothing: (heading.stringValue, isBusy) = (L("read.nothing"), false)
        case .failed: (heading.stringValue, isBusy) = (L("read.failed"), false)
        case .found(let result):
            (heading.stringValue, isBusy) = (L("read.copied"), false)
            show(result)
        }
        spinner.isHidden = !isBusy
        if isBusy { spinner.startAnimation(nil) } else { spinner.stopAnimation(nil) }
        resize()
        if !isBusy { leaveLater() }
        switch state {
        case .reading: break
        case .waiting, .nothing, .failed: Announcement.say(heading.stringValue)
        // Whoever cannot take a glance at it hears how it begins.
        case .found(let result):
            let words = result.text.isEmpty ? result.codes.map(\.text).joined(separator: ", ") : result.text
            Announcement.say(heading.stringValue + ": " + String(words.prefix(300)))
        }
    }

    // MARK: Leaving by itself

    private func leaveLater() {
        leaving?.cancel()
        guard !isKeyWindow else { return }
        let seconds = AccessOptions.current.patience(seconds)
        leaving = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            self?.onClose?()
        }
    }

    override func becomeKey() {
        super.becomeKey()
        leaving?.cancel()
    }

    override func mouseEntered(with event: NSEvent) { leaving?.cancel() }
    override func mouseExited(with event: NSEvent) { if spinner.isHidden { leaveLater() } }

    // MARK: Contents

    private func show(_ result: ReadResult) {
        self.result = result
        let isEmpty = result.text.isEmpty
        scroll.isHidden = isEmpty
        forms.isHidden = isEmpty || result.layout == result.text
        footer.isHidden = isEmpty
        if !isEmpty { show(.text) }
        codes.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for code in result.codes.prefix(4) {
            let row = CodeRow(code) { [weak self] in self?.onCopy?($0) }
            codes.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: codes.widthAnchor).isActive = true
        }
        codes.isHidden = result.codes.isEmpty
        makeFirstResponder(isEmpty ? nil : text)
    }

    /// Paragraphs fit into the panel. What is shown as it was on the screen keeps its lines, however long they are.
    private func show(_ form: Form) {
        let isLayout = form == .layout, endless = CGFloat.greatestFiniteMagnitude
        forms.selectedSegment = form.rawValue
        text.font = isLayout ? .monospacedSystemFont(ofSize: 12, weight: .regular) : .systemFont(ofSize: 13)
        text.isHorizontallyResizable = isLayout
        text.textContainer?.widthTracksTextView = !isLayout
        text.textContainer?.size = CGSize(width: isLayout ? endless : Self.width - 32, height: endless)
        scroll.hasHorizontalScroller = isLayout
        text.string = isLayout ? result.layout : result.text
        text.setSelectedRange(NSRange(location: 0, length: 0))
        for link in WebLinks.links(in: text.string) {
            text.textStorage?.addAttribute(.link, value: link.url, range: NSRange(link.range))
        }
        guard let layout = text.layoutManager, let container = text.textContainer else { return }
        layout.ensureLayout(for: container)
        let size = layout.usedRect(for: container).size
        text.frame.size = CGSize(width: isLayout ? max(ceil(size.width), Self.width - 32) : Self.width - 32, height: ceil(size.height) + 8)
        textHeight.constant = min(Self.tallest, ceil(size.height) + 8)
    }

    private func build() {
        heading.maximumNumberOfLines = 2
        heading.lineBreakMode = .byWordWrapping
        heading.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        spinner.style = .spinning
        spinner.controlSize = .small
        let close = PanelButton(
            image: NSImage(systemSymbolName: "xmark", accessibilityDescription: L("action.close")) ?? NSImage(), target: self,
            action: #selector(closePanel))
        close.isBordered = false
        close.contentTintColor = .white.withAlphaComponent(0.76)
        close.toolTip = L("action.close") + " (esc)"
        let header = NSStackView(views: [spinner, heading, NSView(), close])
        header.spacing = 8

        text.isRichText = false
        text.allowsUndo = true
        text.drawsBackground = false
        text.textContainerInset = CGSize(width: 0, height: 4)
        text.isAutomaticQuoteSubstitutionEnabled = false
        text.isAutomaticDashSubstitutionEnabled = false
        text.textContainer?.lineFragmentPadding = 0
        text.setAccessibilityLabel(L("access.text"))
        text.maxSize = CGSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        scroll.documentView = text
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.isHidden = true
        textHeight.isActive = true

        codes.orientation = .vertical
        codes.alignment = .leading
        codes.spacing = 8
        codes.isHidden = true

        forms.segmentCount = 2
        forms.setLabel(L("read.form.text"), forSegment: Form.text.rawValue)
        forms.setLabel(L("read.form.layout"), forSegment: Form.layout.rawValue)
        forms.toolTip = L("read.form.help")
        forms.controlSize = .small
        forms.target = self
        forms.action = #selector(changeForm)
        let copy = PanelButton(title: L("action.copy"), target: self, action: #selector(copyText))
        copy.controlSize = .small
        copy.keyEquivalent = "\r"
        for view in [forms, NSView(), copy] { footer.addArrangedSubview(view) }
        footer.isHidden = true

        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 10
        for view in [header, scroll, codes, footer] {
            stack.addArrangedSubview(view)
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        stack.widthAnchor.constraint(equalToConstant: Self.width - 32).isActive = true
        let glass = GlassView(stack, insets: NSEdgeInsets(top: 14, left: 16, bottom: 14, right: 16), cornerRadius: 20, isDark: true)
        glass.addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
        contentView = glass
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
        let x = area.maxX + Self.gap + size.width <= limits.maxX ? area.maxX + Self.gap
            : area.minX - Self.gap - size.width >= limits.minX ? area.minX - Self.gap - size.width : area.midX - size.width / 2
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

    @objc private func changeForm() {
        show(Form(rawValue: forms.selectedSegment) ?? .text)
        resize()
        copyText()
    }

    /// What is selected, or everything.
    @objc private func copyText() {
        let range = text.selectedRange()
        onCopy?(range.length > 0 ? (text.string as NSString).substring(with: range) : text.string)
        heading.stringValue = L("read.copied")
        Announcement.say(heading.stringValue)
    }
}

// The panel is not the key window until somebody wants to type, but its controls work at the first click.

private final class PanelButton: NSButton {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

private final class PanelSegments: NSSegmentedControl {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

private final class PanelTextView: NSTextView {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    // To the next control. With Option it is still a tab.
    override func insertTab(_ sender: Any?) { window?.selectNextKeyView(sender) }
    override func insertBacktab(_ sender: Any?) { window?.selectPreviousKeyView(sender) }
}

/// The text of a code with what can be done with it.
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
        icon.setAccessibilityElement(false)
        let label = NSTextField.plain(size: 12.5)
        label.stringValue = code.text
        label.isSelectable = true
        label.lineBreakMode = .byTruncatingMiddle
        label.toolTip = code.text
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        label.setContentHuggingPriority(.defaultLow, for: .horizontal)
        for view in [icon, label] { addArrangedSubview(view) }
        if WebLinks.url(of: code.text) != nil { addArrangedSubview(button(L("read.open"), #selector(open))) }
        addArrangedSubview(button(L("action.copy"), #selector(copyCode)))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    private func button(_ title: String, _ action: Selector) -> NSButton {
        let button = PanelButton(title: title, target: self, action: action)
        button.controlSize = .small
        // There may be several rows.
        button.setAccessibilityLabel(title + " " + code.text)
        return button
    }

    @objc private func open() { if let link = WebLinks.url(of: code.text) { NSWorkspace.shared.open(link) } }
    @objc private func copyCode() { onCopy(code.text) }
}
