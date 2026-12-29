import AppKit
import ScreenshotKit

/// The controls of a recording. Before it begins they say what will be in it, afterwards how long it is and how to end
/// it. Can be moved anywhere and is never part of the movie.
final class RecordBar: NSPanel {
    enum Action { case start, cancel, stop, pause, restart, discard, microphone }

    var onAction: ((Action) -> Void)?

    private let preferences: Preferences
    private let caption = NSTextField.plain(size: 11, color: .white.withAlphaComponent(0.86))
    private let time = NSTextField.plain(size: 13, weight: .semibold, digits: true, color: .white)
    private let bytes = NSTextField.plain(size: 11.5, digits: true, color: .white.withAlphaComponent(0.72))
    /// Moves with what the microphone hears.
    private let wave = NSImageView()
    private let light = CALayer()
    private var pauseButton: BarButton?
    private var toggles: [(key: PreferenceKey<Bool>, button: BarButton)] = []
    private var formatButton: BarMenuButton?
    private var isRunning = false

    init(preferences: Preferences) {
        self.preferences = preferences
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue + 1)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityLabel(L("record.controls"))
        caption.alignment = .center
    }

    /// Only before the recording: afterwards the keyboard belongs to whatever is recorded.
    override var canBecomeKey: Bool { !isRunning }

    override func keyDown(with event: NSEvent) {
        switch Int(event.keyCode) {
        case KeyCode.returnKey, KeyCode.enter: onAction?(.start)
        case KeyCode.escape: onAction?(.cancel)
        default: super.keyDown(with: event)
        }
    }

    // MARK: Before

    /// `target` decides about the place: below the area, or in the lower part of a whole display.
    func showOptions(for target: RecordTarget) {
        isRunning = false
        toggles = [
            (Key.recordSystemSound, toggle(Key.recordSystemSound, "speaker.wave.2.fill", L("record.systemSound"))),
            (Key.recordMicrophone, toggle(Key.recordMicrophone, "mic.fill", L("record.microphone"))),
            (Key.recordPointer, toggle(Key.recordPointer, "cursorarrow", L("record.pointer"))),
            (Key.recordClicks, toggle(Key.recordClicks, "cursorarrow.rays", L("record.clicks"))),
        ]
        let format = BarMenuButton { [weak self] in self?.formatMenu() ?? NSMenu() }
        describe(format, L("record.format"))
        formatButton = format
        let cancel = button("xmark", L("action.cancel"), .cancel)
        let start = ProminentButton(symbol: "record.circle", title: L("record.start"), color: .systemRed, target: self, action: #selector(begin))
        start.onFocusChange = { [weak self] in self?.describe($0 ? L("record.start") + "  ↩" : nil) }
        show([group(toggles.map(\.button)), group([format, Hairline(), cancel]), start])
        refresh()
        place(for: target)
        alphaValue = 0
        makeKeyAndOrderFront(nil)
        NSAnimationContext.runAnimationGroup { $0.duration = 0.18; animator().alphaValue = 1 }
    }

    /// A ring around the microphone that fills up while it hears something. Nil takes it away.
    func show(level: Double?) { toggles.first { $0.key.name == Key.recordMicrophone.name }?.button.level = level }

    /// Another process may have changed what is shown here.
    func refresh() {
        for (key, button) in toggles {
            button.isChosen = preferences[key]
            // Animations are silent.
            if key.name == Key.recordSystemSound.name || key.name == Key.recordMicrophone.name { button.isEnabled = !preferences[Key.recordFormat].movie.isAnimation }
        }
        formatButton?.title = preferences[Key.recordFormat].name
        resize()
    }

    private func toggle(_ key: PreferenceKey<Bool>, _ symbol: String, _ name: String) -> BarButton {
        let button = BarButton(.symbol(symbol), label: name) { [weak self] in
            guard let self else { return }
            preferences[key].toggle()
            if key.name == Key.recordMicrophone.name, preferences[key] { onAction?(.microphone) }
            refresh()
        }
        describe(button, name)
        return button
    }

    private func formatMenu() -> NSMenu {
        let menu = NSMenu()
        for format in RecordFormat.allCases {
            menu.addItem(BarMenuItem(format.name, isOn: preferences[Key.recordFormat] == format, detail: L("record.format.\(format.rawValue)")) { [weak self] in
                self?.preferences[Key.recordFormat] = format
                self?.refresh()
            })
        }
        menu.addItem(.separator())
        menu.addItem(submenu(L("record.rate"), [30, 60], Key.recordRate) { L("record.rate.value", $0) })
        menu.addItem(submenu(L("record.countdown"), [0, 3, 5], Key.recordCountdown) { $0 == 0 ? L("record.countdown.none") : L("record.countdown.value", $0) })
        return menu
    }

    private func submenu(_ title: String, _ values: [Int], _ key: PreferenceKey<Int>, _ name: (Int) -> String) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: nil, keyEquivalent: ""), menu = NSMenu()
        for value in values {
            menu.addItem(BarMenuItem(name(value), isOn: preferences[key] == value) { [weak self] in self?.preferences[key] = value })
        }
        item.submenu = menu
        return item
    }

    // MARK: While it runs

    func showControls() {
        isRunning = true
        toggles = []
        formatButton = nil
        let dot = NSView()
        dot.wantsLayer = true
        light.backgroundColor = NSColor.systemRed.cgColor
        light.cornerRadius = 4.5
        light.frame = CGRect(x: 0, y: 0, width: 9, height: 9)
        dot.layer?.addSublayer(light)
        dot.widthAnchor.constraint(equalToConstant: 9).isActive = true
        dot.heightAnchor.constraint(equalToConstant: 9).isActive = true
        time.setAccessibilityLabel(L("record.time"))
        wave.symbolConfiguration = .init(pointSize: 12, weight: .semibold)
        wave.contentTintColor = .white
        wave.isHidden = true
        let numbers = NSStackView(views: [dot, time, wave, bytes])
        numbers.spacing = 7
        numbers.edgeInsets = NSEdgeInsets(top: 0, left: 8, bottom: 0, right: 6)
        numbers.heightAnchor.constraint(equalToConstant: BarButton.side).isActive = true
        let pause = button("pause.fill", L("record.pause"), .pause)
        pauseButton = pause
        let stop = ProminentButton(symbol: "stop.fill", title: L("record.stop"), color: .systemRed, target: self, action: #selector(end))
        show([group([numbers]), group([pause, button("arrow.counterclockwise", L("record.restart"), .restart), button("trash", L("record.discard"), .discard)]), stop])
        show(RecordProgress(seconds: 0, bytes: 0), isPaused: false)
        resize()
        // The keyboard goes back to where it was.
        orderFrontRegardless()
        resignKey()
    }

    func show(_ progress: RecordProgress, isPaused: Bool) {
        time.stringValue = Self.text(progress.seconds)
        bytes.stringValue = ByteCountFormatter.string(fromByteCount: progress.bytes, countStyle: .file)
        wave.isHidden = progress.microphoneLevel == nil
        if let level = progress.microphoneLevel {
            wave.image = NSImage(systemSymbolName: "waveform", variableValue: level, accessibilityDescription: L("record.microphone"))
        }
        light.opacity = isPaused ? 0.35 : Int(progress.seconds * 2).isMultiple(of: 2) ? 1 : 0.55
        pauseButton?.show(.symbol(isPaused ? "play.fill" : "pause.fill"))
        pauseButton?.setAccessibilityLabel(isPaused ? L("record.resume") : L("record.pause"))
        resize()
    }

    /// `1:23:45` or `03:45`.
    static func text(_ seconds: Double) -> String {
        let all = Int(max(seconds, 0)), hours = all / 3600
        return hours > 0 ? String(format: "%d:%02d:%02d", hours, all / 60 % 60, all % 60) : String(format: "%02d:%02d", all / 60, all % 60)
    }

    func showFinishing() {
        let spinner = NSProgressIndicator()
        spinner.style = .spinning
        spinner.controlSize = .small
        spinner.startAnimation(nil)
        let label = NSTextField.plain(size: 13, weight: .medium, color: .white)
        label.stringValue = L("record.finishing")
        let row = NSStackView(views: [spinner, label])
        row.spacing = 8
        row.edgeInsets = NSEdgeInsets(top: 0, left: 8, bottom: 0, right: 10)
        row.heightAnchor.constraint(equalToConstant: BarButton.side).isActive = true
        show([group([row])])
        resize()
    }

    func disappear() {
        guard contentView != nil else { return }
        onAction = nil
        orderOut(nil)
        contentView = nil
        close()
    }

    // MARK: Layout

    private func show(_ groups: [NSView]) {
        let row = NSStackView(views: groups), container = NSGlassEffectContainerView()
        row.spacing = 8
        container.spacing = 8
        container.contentView = row
        caption.stringValue = " "
        let column = NSStackView(views: [container, caption])
        column.orientation = .vertical
        column.spacing = 8
        column.edgeInsets = NSEdgeInsets(top: 8, left: 8, bottom: 4, right: 8)
        contentView = column
    }

    private func group(_ views: [NSView]) -> NSView {
        let row = NSStackView(views: views)
        row.spacing = 2
        return GlassView(row, insets: NSEdgeInsets(top: 4, left: 4, bottom: 4, right: 4), cornerRadius: BarButton.barHeight / 2)
    }

    private func button(_ symbol: String, _ name: String, _ action: Action) -> BarButton {
        let button = BarButton(.symbol(symbol), label: name) { [weak self] in self?.onAction?(action) }
        describe(button, name)
        return button
    }

    private func describe(_ button: BarButton, _ name: String) { button.onFocusChange = { [weak self] in self?.describe($0 ? name : nil) } }
    private func describe(_ text: String?) { caption.stringValue = text ?? " " }

    /// Keeps the middle where it is.
    private func resize() {
        guard let contentView else { return }
        let size = contentView.fittingSize
        guard size != frame.size else { return }
        setFrame(CGRect(x: (frame.midX - size.width / 2).rounded(), y: frame.maxY - size.height, width: size.width, height: size.height), display: true)
    }

    private func place(for target: RecordTarget) {
        guard let contentView, let screen = Desktop.screen(at: CGPoint(x: target.area.midX, y: target.area.midY)) else { return }
        let size = contentView.fittingSize, visible = Desktop.flipped(screen.visibleFrame)
        var origin = Placement.toolbar(size: size, around: target.area, in: visible, gap: 10)
        if target.isWholeDisplay { origin = CGPoint(x: visible.midX - size.width / 2, y: visible.maxY - size.height - 48) }
        setFrame(Desktop.flipped(CGRect(origin: origin, size: size)), display: true)
    }

    @objc private func begin() { onAction?(.start) }
    @objc private func end() { onAction?(.stop) }
}

/// A word in a bar that opens a menu.
final class BarMenuButton: BarButton {
    private let menuToShow: () -> NSMenu

    init(_ menu: @escaping () -> NSMenu) {
        menuToShow = menu
        super.init(.text(""), label: "", isWide: true) {}
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var title: String {
        didSet {
            attributedTitle = NSAttributedString(string: title + " ", attributes: [.font: NSFont.systemFont(ofSize: 12.5, weight: .semibold), .foregroundColor: NSColor.white])
            image = NSImage(systemSymbolName: "chevron.down", accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 8.5, weight: .bold))
            imagePosition = .imageTrailing
            setAccessibilityLabel(title)
        }
    }

    override var intrinsicContentSize: NSSize { NSSize(width: ceil(attributedTitle.size().width) + 28, height: BarButton.side) }

    override func mouseDown(with event: NSEvent) { menuToShow().popUp(positioning: nil, at: CGPoint(x: 0, y: isFlipped ? bounds.maxY + 6 : -6), in: self) }
    override func accessibilityPerformPress() -> Bool {
        menuToShow().popUp(positioning: nil, at: .zero, in: self)
        return true
    }
}

final class BarMenuItem: NSMenuItem {
    private let choose: () -> Void

    init(_ title: String, isOn: Bool, detail: String? = nil, choose: @escaping () -> Void) {
        self.choose = choose
        super.init(title: title, action: #selector(perform), keyEquivalent: "")
        target = self
        state = isOn ? .on : .off
        if let detail { subtitle = detail }
    }

    @available(*, unavailable) required init(coder: NSCoder) { fatalError() }

    @objc private func perform() { choose() }
}
