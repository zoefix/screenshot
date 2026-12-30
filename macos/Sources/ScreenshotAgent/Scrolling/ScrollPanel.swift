import AppKit
import ScreenshotKit

/// The controls of a long capture, next to the area: how it is going, a small picture of it, and the way out.
final class ScrollPanel: NSPanel {
    enum Action { case finish, cancel, turn, play }

    enum State {
        case ready, finishing
        case scrolling(StitchProgress)
    }

    var onAction: ((Action) -> Void)?
    /// Whether there is a button that lets the page turn by itself. The space bar does the same.
    var canPlay = false { didSet { if canPlay != oldValue { offerPlaying() } } }

    /// For displays with two pixels per point.
    static let previewPixels = CGSize(width: 352, height: 640)
    private static let width: CGFloat = 212
    private static let previewLimit = CGSize(width: 176, height: 320)
    /// The last pictures of a page that has just stopped may still be on their way.
    private static let echo = Duration.seconds(1)

    private let area: CGRect
    private let now: () -> ContinuousClock.Instant
    private lazy var playButton = BarButton(.symbol("play.fill"), label: L("scroll.auto.start"), key: "␣") { [weak self] in self?.onAction?(.play) }
    private lazy var directionButton = WordButton(padding: 11, rest: 0.16) { [weak self] in self?.onAction?(.turn) }
    private let message = NSTextField.plain(size: 12.5, weight: .medium)
    private let preview = NSView()
    private let length = NSTextField.plain(size: 11.5, digits: true, color: .white.withAlphaComponent(0.76))
    private let spinner = NSProgressIndicator()
    private lazy var doneButton = ProminentButton(
        symbol: "checkmark", title: L("action.done"), key: "↩", isWide: true, target: self, action: #selector(finish))
    private lazy var cancelButton = WordButton(height: BarButton.barHeight, rest: 0.16) { [weak self] in self?.onAction?(.cancel) }
    private lazy var previewWidth = preview.widthAnchor.constraint(equalToConstant: 0)
    private lazy var previewHeight = preview.heightAnchor.constraint(equalToConstant: 0)
    private var picture: Bitmap?

    private var state = State.ready
    /// The page turns by itself.
    private var isPlaying = false
    /// Why it has stopped, as long as nothing else has happened since.
    private var ending: (reason: ScrollEnding, moment: ContinuousClock.Instant)?
    /// What VoiceOver has said last.
    private var said = ""

    /// `area` is in desktop points. Checks have a clock of their own.
    init(beside area: CGRect, now: @escaping () -> ContinuousClock.Instant = { ContinuousClock.now }) {
        self.area = area
        self.now = now
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue + 1)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        setAccessibilityLabel(L("selection.scroll"))
        build()
    }

    override var canBecomeKey: Bool { true }

    func appear() {
        resize()
        alphaValue = 0
        // Return, Escape and Space work until the user clicks into the page.
        makeKeyAndOrderFront(nil)
        NSAnimationContext.runAnimationGroup { $0.duration = 0.18; animator().alphaValue = 1 }
        Announcement.say(text, waits: true)
    }

    func disappear() {
        guard contentView != nil else { return }
        spinner.stopAnimation(nil)
        orderOut(nil)
        preview.layer?.contents = nil
        picture = nil
        contentView = nil
        close()
    }

    // MARK: Keyboard

    private var buttons: [GlassButton] { [playButton, directionButton, doneButton, cancelButton] }

    override func keyDown(with event: NSEvent) {
        guard event.modifierFlags.isDisjoint(with: [.command, .control, .option]) else { return super.keyDown(with: event) }
        switch Int(event.keyCode) {
        case KeyCode.space where canPlay: if !event.isARepeat, playButton.isEnabled { onAction?(.play) }
        case KeyCode.tab: buttons.moveKeyboard(event.modifierFlags.contains(.shift) ? -1 : 1)
        default: super.keyDown(with: event)
        }
    }

    // MARK: What there is to see

    /// What it says at the moment.
    var text: String { message.stringValue }

    func show(_ state: State, isHorizontal: Bool) {
        self.state = state
        directionButton.image = NSImage(systemSymbolName: isHorizontal ? "arrow.right" : "arrow.down", accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 11, weight: .bold))
        directionButton.show(WordButton.words(L(isHorizontal ? "scroll.sideways" : "scroll.down"), size: 12))
        switch state {
        case .ready:
            length.stringValue = ""
            previewHeight.constant = 0
            preview.layer?.contents = nil
            show(isPlaying: false)
        case .finishing:
            for button in [playButton, directionButton, doneButton] as [GlassButton] { button.isEnabled = false }
            spinner.isHidden = false
            spinner.startAnimation(nil)
            show(isPlaying: false)
        case .scrolling(let progress):
            length.stringValue = L("scroll.length", progress.length.formatted())
            if hasGoneOn(progress.result) { ending = nil }
            showWords()
        }
    }

    /// The user scrolls by hand, so it does not matter any more why the page has stopped.
    private func hasGoneOn(_ result: StitchProgress.Result) -> Bool {
        guard let ending, now() - ending.moment > Self.echo else { return false }
        return result != .unchanged && !(result == .lost && ending.reason == .lost)
    }

    /// Whether the page turns by itself, and why it does not any more.
    func show(isPlaying: Bool, because reason: ScrollEnding? = nil) {
        self.isPlaying = isPlaying
        ending = reason.map { (reason: $0, moment: now()) }
        let name = L(isPlaying ? "scroll.auto.pause" : "scroll.auto.start")
        playButton.show(.symbol(isPlaying ? "pause.fill" : "play.fill"))
        playButton.name(name, key: "␣")
        playButton.toolTip = L("scroll.auto.key", name)
        showWords()
    }

    /// The whole capture so far, always complete, so that the end is in sight.
    func show(_ bitmap: Bitmap) {
        picture = bitmap
        let factor = min(Self.previewLimit.width / bitmap.size.width, Self.previewLimit.height / bitmap.size.height)
        previewWidth.constant = max(12, (bitmap.size.width * factor).rounded())
        previewHeight.constant = max(12, (bitmap.size.height * factor).rounded())
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        preview.layer?.contents = bitmap.surface
        CATransaction.commit()
        resize()
    }

    private func offerPlaying() {
        playButton.isHidden = !canPlay
        // With the keyboard navigation of the system, Space presses whatever has the focus.
        if canPlay, NSApplication.shared.isFullKeyboardAccessEnabled { playButton.takeKeyboard() }
        showWords()
    }

    private func showWords() {
        let (text, isWarning) = words
        message.stringValue = text
        message.textColor = isWarning ? .warning : .labelColor
        resize()
        // As long as everything goes on as before there is nothing to say.
        guard isWarning || isPlaying || ending != nil else { return said = "" }
        if text != said { Announcement.say(text, waits: true) }
        said = text
    }

    private var words: (text: String, isWarning: Bool) {
        if case .finishing = state { return (L("scroll.finishing"), false) }
        if isPlaying { return (L("scroll.auto.going"), false) }
        if let ending { return (ending.reason.text, ending.reason.isWarning) }
        guard case .scrolling(let progress) = state else { return (L(canPlay ? "scroll.auto.begin" : "scroll.begin"), false) }
        switch progress.result {
        case .appended, .unchanged: return (L("scroll.going"), false)
        case .lost: return (L("scroll.lost"), true)
        case .full: return (L("scroll.full"), true)
        }
    }

    // MARK: Layout

    private func build() {
        playButton.isHidden = true
        directionButton.imagePosition = .imageLeading
        directionButton.toolTip = L("scroll.turn")
        message.maximumNumberOfLines = 0
        message.lineBreakMode = .byWordWrapping
        message.alignment = .center
        message.preferredMaxLayoutWidth = Self.width - 32
        length.alignment = .center
        preview.wantsLayer = true
        preview.layer?.cornerRadius = 6
        preview.layer?.cornerCurve = .continuous
        preview.layer?.masksToBounds = true
        preview.layer?.borderWidth = 0.5
        preview.layer?.borderColor = NSColor.white.withAlphaComponent(0.4).cgColor
        previewWidth.isActive = true
        previewHeight.isActive = true
        spinner.style = .spinning
        spinner.controlSize = .small
        spinner.isHidden = true

        doneButton.keyEquivalent = "\r"
        cancelButton.keyEquivalent = "\u{1b}"
        cancelButton.show(WordButton.words(L("action.cancel")))
        cancelButton.name(L("action.cancel"), key: "esc")
        cancelButton.setContentHuggingPriority(.defaultLow, for: .horizontal)

        let controls = NSStackView(views: [playButton, directionButton])
        controls.spacing = 6
        // Not all texts are of the same height. Above them, the controls stay under the pointer.
        let stack = NSStackView(views: [controls, message, preview, length, spinner, doneButton, cancelButton])
        stack.orientation = .vertical
        stack.alignment = .centerX
        stack.spacing = 10
        stack.widthAnchor.constraint(equalToConstant: Self.width - 32).isActive = true
        for button in [doneButton, cancelButton] { button.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        contentView = GlassView(stack, insets: NSEdgeInsets(top: 14, left: 16, bottom: 14, right: 16), cornerRadius: 22, isDark: true)
    }

    /// Right of the area, left of it, or inside of its right edge. Grows downwards while the picture gets longer.
    private func resize() {
        guard let contentView, let screen = Desktop.screen(at: CGPoint(x: area.midX, y: area.midY)) else { return }
        length.isHidden = length.stringValue.isEmpty
        preview.isHidden = previewHeight.constant == 0
        let size = contentView.fittingSize, place = Desktop.flipped(area), limits = screen.visibleFrame.insetBy(dx: 12, dy: 12)
        guard !isVisible else {
            let top = min(max(frame.maxY, limits.minY + size.height), limits.maxY)
            return setFrame(CGRect(x: frame.minX, y: top - size.height, width: size.width, height: size.height), display: true)
        }
        let x = place.maxX + 16 + size.width <= limits.maxX ? place.maxX + 16
            : place.minX - 16 - size.width >= limits.minX ? place.minX - 16 - size.width : limits.maxX - size.width
        let top = min(max(place.maxY, limits.minY + size.height + 360), limits.maxY)
        setFrame(CGRect(x: x.rounded(), y: top - size.height, width: size.width, height: size.height), display: true)
    }

    @objc private func finish() { onAction?(.finish) }
}

/// Without a mouse this is the way back from the page.
extension ScrollPanel: FloatingWindow {
    func takeKeyboard() { makeKeyAndOrderFront(nil) }
}
