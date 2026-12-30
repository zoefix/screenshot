import AppKit
import ScreenshotKit

/// The controls of a recording. Before it begins they say what will be in it, afterwards how long it is, what is in it and how
/// to end it. Can be moved anywhere and is never part of the movie.
final class RecordBar: NSPanel {
    enum Action: Equatable {
        case start, cancel, stop, pause, restart, discard, draw
        /// These sounds are silent from now on, and all others are to be heard.
        case mute(Set<RecordResult.Sound>)
    }

    var onAction: ((Action) -> Void)?

    private let preferences: Preferences
    private let menus: RecordMenus
    private let caption = RecordCaption()
    private let time = NSTextField.plain(size: 13, weight: .semibold, digits: true, color: .white)
    private let bytes = NSTextField.plain(size: 11.5, digits: true, color: .white.withAlphaComponent(0.72))
    private let wave = LevelWave()
    private let light = CALayer()
    private var pauseButton: BarButton?
    private var drawButton: BarButton?
    private var formatButton: BarMenuButton?
    private var toggles: [(button: RecordToggle, isOn: () -> Bool, isEnabled: () -> Bool)] = []
    /// All of them, in the order in which the keyboard goes through them.
    private var buttons: [GlassButton] = []
    private var muted: Set<RecordResult.Sound> = []
    private var isRunning = false
    /// Somebody wants to use the controls without a mouse.
    private var isInvited = false

    init(preferences: Preferences, menus: RecordMenus) {
        self.preferences = preferences
        self.menus = menus
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = RecordLevel.controls
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityLabel(L("record.controls"))
    }

    /// Before the recording. Afterwards the keyboard belongs to whatever is recorded, unless somebody asks for it.
    override var canBecomeKey: Bool { !isRunning || isInvited }

    override func keyDown(with event: NSEvent) {
        switch Int(event.keyCode) {
        case KeyCode.returnKey, KeyCode.enter: onAction?(isRunning ? .stop : .start)
        case KeyCode.escape: if isRunning { returnKeyboard() } else { onAction?(.cancel) }
        case KeyCode.tab: buttons.moveKeyboard(event.modifierFlags.contains(.shift) ? -1 : 1)
        case KeyCode.left: buttons.moveKeyboard(-1)
        case KeyCode.right: buttons.moveKeyboard(1)
        default: if event.charactersIgnoringModifiers?.lowercased() == "d" { onAction?(.draw) } else { super.keyDown(with: event) }
        }
    }

    func takeKeyboard() {
        isInvited = true
        makeKeyAndOrderFront(nil)
        // The way to the end first: that is what most people come for.
        buttons.last?.takeKeyboard()
    }

    /// To where it was. The controls stay where they are.
    private func returnKeyboard() {
        isInvited = false
        guard isKeyWindow else { return }
        orderFrontRegardless()
        resignKey()
    }

    /// The next click on a button leaves the keyboard alone again.
    override func resignKey() {
        super.resignKey()
        isInvited = false
        if isRunning { makeFirstResponder(nil) }
    }

    // MARK: Before

    /// `target` decides about the place: below the area, or in the lower part of a whole display.
    func showOptions(for target: RecordTarget) {
        offerOptions()
        place(for: target)
        alphaValue = 0
        makeKeyAndOrderFront(nil)
        NSAnimationContext.runAnimationGroup { $0.duration = 0.18; animator().alphaValue = 1 }
    }

    /// Only what is in it. Checks look at that without a window on the screen.
    func offerOptions() {
        isRunning = false
        toggles = []
        buttons = []
        let contents: [NSView] = [
            toggle(Key.recordSystemSound, .sound, L("record.systemSound")), microphone(), wave, camera(showsArrow: true),
            toggle(Key.recordPointer, .pointer, L("record.pointer")), toggle(Key.recordClicks, .clicks, L("record.clicks")), keys(showsArrow: true),
            Hairline(), draw(),
        ]
        let format = BarMenuButton { [weak self] in self?.menus.format() ?? NSMenu() }
        describe(format, L("record.format"))
        formatButton = format
        let others = group([format, Hairline(), button("xmark", L("action.cancel"), .cancel, key: "esc")])
        let start = ProminentButton(symbol: "record.circle", title: L("record.start"), color: .systemRed, target: self, action: #selector(begin))
        describe(start, L("record.start"), key: "↩")
        show([group(contents), others, start])
        refresh()
    }

    /// How loud the microphone is, from 0 to 1.
    func show(level: Double) { wave.level = level }

    func show(isDrawing: Bool) { drawButton?.isChosen = isDrawing }

    /// Something else may have changed what is shown here.
    func refresh() {
        for (button, isOn, isEnabled) in toggles {
            button.isOn = isOn()
            button.isEnabled = isEnabled()
        }
        formatButton?.show(preferences[Key.recordFormat].name, as: L("record.format"))
        wave.isHidden = isRunning ? muted.contains(.microphone) : !(preferences[Key.recordMicrophone] && hasSound)
        resize()
    }

    /// Animations are silent.
    private var hasSound: Bool { !preferences[Key.recordFormat].movie.isAnimation }

    // MARK: What is in it

    private func microphone() -> NSView {
        let name = L("record.microphone")
        let toggle = RecordToggle(.microphone, name: name, menu: { [menus] in menus.microphone() }, showsArrow: true) { [weak self] in
            self?.change(Key.recordMicrophone)
        }
        return add(toggle, name, isOn: { [preferences] in preferences[Key.recordMicrophone] }) { [weak self] in self?.hasSound == true }
    }

    private func camera(showsArrow: Bool) -> NSView {
        let name = L("record.camera")
        let toggle = RecordToggle(.camera, name: name, menu: { [menus] in menus.camera() }, showsArrow: showsArrow) { [weak self] in
            self?.change(Key.recordCamera)
        }
        return add(toggle, name, isOn: { [preferences] in preferences[Key.recordCamera] })
    }

    private func keys(showsArrow: Bool) -> NSView {
        let name = L("record.keys")
        let toggle = RecordToggle(.keys, name: name, menu: { [menus] in menus.keys() }, showsArrow: showsArrow) { [weak self] in
            guard let self else { return }
            menus.toggleKeys()
            refresh()
        }
        return add(toggle, name, isOn: { [preferences] in preferences[Key.recordKeys] != .off })
    }

    private func draw() -> NSView {
        let button = button("pencil.tip", L("record.draw"), .draw, key: "D", kind: .toggle)
        drawButton = button
        return button
    }

    private func toggle(_ key: PreferenceKey<Bool>, _ symbol: RecordToggle.Symbol, _ name: String) -> NSView {
        let toggle = RecordToggle(symbol, name: name) { [weak self] in self?.change(key) }
        let isSound = key.name == Key.recordSystemSound.name
        return add(toggle, name, isOn: { [preferences] in preferences[key] }) { [weak self] in !isSound || self?.hasSound == true }
    }

    /// While it is recorded a sound can only become silent: its track is there from the beginning.
    private func mute(_ sound: RecordResult.Sound, _ symbol: RecordToggle.Symbol, _ name: String) -> NSView {
        let toggle = RecordToggle(symbol, name: name) { [weak self] in
            guard let self else { return }
            if muted.remove(sound) == nil { muted.insert(sound) }
            refresh()
            onAction?(.mute(muted))
        }
        return add(toggle, name, isOn: { [weak self] in self?.muted.contains(sound) == false })
    }

    /// Whoever has to do something about it follows the preferences.
    private func change(_ key: PreferenceKey<Bool>) {
        preferences[key].toggle()
        refresh()
    }

    private func add(_ toggle: RecordToggle, _ name: String, isOn: @escaping () -> Bool, isEnabled: @escaping () -> Bool = { true }) -> NSView {
        toggles.append((toggle, isOn, isEnabled))
        describe(toggle, name)
        return toggle
    }

    // MARK: While it runs

    /// `sounds` are those that are recorded.
    func showControls(sounds: [RecordResult.Sound]) {
        offerControls(sounds: sounds)
        // The keyboard goes back to where it was.
        orderFrontRegardless()
        resignKey()
    }

    func offerControls(sounds: [RecordResult.Sound]) {
        isRunning = true
        isInvited = false
        toggles = []
        buttons = []
        muted = []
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
        bytes.setAccessibilityLabel(L("access.record.bytes"))
        let numbers = NSStackView(views: [dot, time, bytes])
        numbers.spacing = 7
        numbers.edgeInsets = NSEdgeInsets(top: 0, left: 8, bottom: 0, right: 8)
        numbers.heightAnchor.constraint(equalToConstant: BarButton.side).isActive = true
        var contents: [NSView] = []
        if sounds.contains(.system) { contents.append(mute(.system, .sound, L("record.systemSound"))) }
        if sounds.contains(.microphone) { contents += [mute(.microphone, .microphone, L("record.microphone")), wave] }
        contents += [camera(showsArrow: false), toggle(Key.recordClicks, .clicks, L("record.clicks")), keys(showsArrow: false), draw()]
        let pause = button("pause.fill", L("record.pause"), .pause)
        pauseButton = pause
        let others = [pause, button("arrow.counterclockwise", L("record.restart"), .restart), button("trash", L("record.discard"), .discard)]
        let stop = ProminentButton(symbol: "stop.fill", title: L("action.done"), color: .systemRed, target: self, action: #selector(end))
        describe(stop, L("record.stop"), key: preferences[Key.recordShortcut]?.displayText ?? "")
        show([group([numbers]), group(contents), group(others), stop])
        show(RecordProgress(seconds: 0, bytes: 0), isPaused: false)
        refresh()
    }

    func show(_ progress: RecordProgress, isPaused: Bool) {
        time.stringValue = Self.text(progress.seconds)
        bytes.stringValue = ByteCountFormatter.string(fromByteCount: progress.bytes, countStyle: .file)
        wave.level = progress.microphoneLevel ?? 0
        // Once a second, and not at all for those who do not want anything to move.
        light.opacity = isPaused ? 0.35 : AccessOptions.current.isCalm || Int(progress.seconds * 2).isMultiple(of: 2) ? 1 : 0.55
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
        toggles = []
        buttons = []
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
        toggles = []
        buttons = []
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
        caption.show(nil)
        let column = NSStackView(views: [container, caption])
        column.orientation = .vertical
        column.spacing = RecordCaption.gap
        column.edgeInsets = RecordCaption.insets
        contentView = column
    }

    private func group(_ views: [NSView]) -> NSView {
        let row = NSStackView(views: views)
        row.spacing = 2
        for view in views where view is LevelWave { row.setCustomSpacing(8, after: view) }
        return GlassView(row, insets: NSEdgeInsets(top: 4, left: 4, bottom: 4, right: 4), cornerRadius: BarButton.barHeight / 2, isDark: true)
    }

    private func button(
        _ symbol: String, _ name: String, _ action: Action, key: String = "", kind: GlassButton.Kind = .action
    ) -> BarButton {
        let button = BarButton(.symbol(symbol), label: name, kind: kind) { [weak self] in self?.onAction?(action) }
        describe(button, name, key: key)
        return button
    }

    private func describe(_ button: GlassButton, _ name: String, key: String = "") {
        button.name(name, key: key)
        button.onFocusChange = { [weak self, weak button] in self?.caption.show($0 ? button?.accessibilityLabel() ?? name : nil, key: key) }
        buttons.append(button)
    }

    /// Keeps the middle where it is, and that of the tools next to it.
    private func resize() {
        guard let contentView else { return }
        let size = contentView.fittingSize, middle = frame.midX
        guard size != frame.size else { return }
        let others = (childWindows ?? []).map { ($0, $0.frame.origin) }
        setFrame(CGRect(x: (middle - size.width / 2).rounded(), y: frame.maxY - size.height, width: size.width, height: size.height), display: true)
        for (other, origin) in others { other.setFrameOrigin(origin) }
    }

    private func place(for target: RecordTarget) {
        guard let contentView, let screen = Desktop.screen(at: CGPoint(x: target.area.midX, y: target.area.midY)) else { return }
        let size = contentView.fittingSize, visible = Desktop.flipped(screen.visibleFrame)
        var origin = Placement.toolbar(size: size, around: target.area, in: visible, gap: 10)
        if target.isWholeDisplay { origin = CGPoint(x: visible.midX - size.width / 2, y: visible.maxY - size.height - 40) }
        setFrame(Desktop.flipped(CGRect(origin: origin, size: size)), display: true)
    }

    @objc private func begin() { onAction?(.start) }
    @objc private func end() { onAction?(.stop) }
}

extension RecordToggle.Symbol {
    static let sound = Self(on: "speaker.wave.2.fill", off: "speaker.slash.fill")
    static let microphone = Self(on: "mic.fill", off: "mic.slash.fill")
    static let camera = Self(on: "video.fill", off: "video.slash.fill")
    static let pointer = Self(on: "cursorarrow", off: "cursorarrow.slash")
    static let clicks = Self(on: "cursorarrow.rays")
    static let keys = Self(on: "keyboard")
}
