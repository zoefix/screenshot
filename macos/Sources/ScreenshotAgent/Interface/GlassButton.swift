import AppKit
import ScreenshotKit

/// What all buttons on glass have in common: they work at the first click, can be reached with the keyboard, tell when somebody is looking at
/// them, and say to VoiceOver what they are.
class GlassButton: NSButton {
    enum Kind {
        /// Does something.
        case action
        /// One of several, of which one is chosen.
        case choice
        /// On or off.
        case toggle
    }

    /// Called with true when the pointer or the keyboard has come here, and with false when it leaves.
    var onFocusChange: ((Bool) -> Void)?
    private(set) var isHovered = false { didSet { refresh() } }
    private(set) var isFocused = false { didSet { refresh() } }

    private let kind: Kind
    /// Only while the keyboard is on its way here. A click must not take it away from where it is.
    private var isInvited = false

    init(_ kind: Kind, frame: CGRect) {
        self.kind = kind
        super.init(frame: frame)
        target = self
        action = #selector(press)
        isBordered = false
        wantsLayer = true
        switch kind {
        case .action: break
        case .choice: setAccessibilityRole(.radioButton)
        case .toggle: setAccessibilityRole(.checkBox)
        }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// What a click, the space bar and VoiceOver do.
    @objc func press() {}

    /// Called whenever it has to look different.
    func refresh() {}

    /// Its name for VoiceOver, and the key that does the same.
    func name(_ name: String, key: String = "") {
        setAccessibilityLabel(name)
        setAccessibilityHelp(key.isEmpty ? nil : L("access.key", SpokenKeys.text(for: key)))
    }

    /// Whether it is chosen, or on. One that only does something has no such state.
    func tell(isOn: Bool) {
        guard kind != .action else { return }
        setAccessibilityValue(isOn ? 1 : 0)
    }

    // MARK: Keyboard

    var hasKeyboard: Bool { window?.firstResponder === self }

    /// Brings the keyboard here even where "Keyboard navigation" is switched off: without a mouse there may be no other way.
    @discardableResult
    func takeKeyboard() -> Bool {
        isInvited = true
        defer { isInvited = false }
        return window?.makeFirstResponder(self) ?? false
    }

    override var acceptsFirstResponder: Bool { isInvited || super.acceptsFirstResponder }

    /// The space bar presses it. Everything else is for whoever is around it.
    override func keyDown(with event: NSEvent) {
        guard Int(event.keyCode) == KeyCode.space, event.modifierFlags.isDisjoint(with: [.command, .control, .option]) else {
            return super.keyDown(with: event)
        }
        if !event.isARepeat { performClick(nil) }
    }

    override func becomeFirstResponder() -> Bool {
        guard super.becomeFirstResponder() else { return false }
        isFocused = true
        onFocusChange?(true)
        return true
    }

    override func resignFirstResponder() -> Bool {
        guard super.resignFirstResponder() else { return false }
        isFocused = false
        onFocusChange?(false)
        return true
    }

    override var focusRingMaskBounds: NSRect { bounds }
    override func drawFocusRingMask() { NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill() }

    // MARK: Pointer

    /// Some bars never take the keyboard, and their buttons have to work at the first click.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeAlways], owner: self))
    }

    override func mouseEntered(with event: NSEvent) {
        isHovered = true
        onFocusChange?(true)
    }

    override func mouseExited(with event: NSEvent) {
        isHovered = false
        onFocusChange?(false)
    }

    // MARK: Look

    override var isHighlighted: Bool { didSet { refresh() } }
    override var isEnabled: Bool { didSet { refresh() } }
    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsetsZero }
}

extension [GlassButton] {
    /// Takes the keyboard from the button that has it to the next one that can be pressed, and around at the ends.
    func moveKeyboard(_ step: Int) {
        let usable = indices.filter { self[$0].hasKeyboard || self[$0].isEnabled && !self[$0].isHidden }
        guard !usable.isEmpty else { return }
        let place = usable.firstIndex { self[$0].hasKeyboard }
        let next = place.map { ($0 + step + usable.count) % usable.count } ?? (step > 0 ? 0 : usable.count - 1)
        self[usable[next]].takeKeyboard()
    }
}
