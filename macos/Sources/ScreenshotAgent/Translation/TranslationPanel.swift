import AppKit
import ScreenshotKit

/// Lies exactly on the pixels that it was made from, so that the words seem to change right on the screen. Takes the keyboard
/// without activating the app.
final class TranslationPanel: NSPanel {
    var onCommand: ((TranslationCommand) -> Void)?
    /// Option is held down, or not any more.
    var onOption: ((Bool) -> Void)?
    /// The user has moved it.
    var onMove: (() -> Void)?
    /// The user has come back to it.
    var onReturn: (() -> Void)?
    private var isArranging = false

    /// `frame` counts from the bottom, as windows do. A picture of a whole display covers the menu bar and the Dock as well.
    init(_ surface: TranslationSurface, frame: CGRect, coversDisplay: Bool) {
        super.init(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        behaveAsTranslation()
        level = coversDisplay ? .statusBar : .floating
        hasShadow = !coversDisplay
        contentView = surface
        delegate = self
        setAccessibilityLabel(L("translate.name"))
    }

    override var canBecomeKey: Bool { true }

    func takeKeyboard() {
        makeKeyAndOrderFront(nil)
        makeFirstResponder(contentView)
    }

    /// Borderless windows are otherwise kept below the menu bar.
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    /// The window changes together with what is in it, so that nothing on the screen jumps.
    func arrange(_ frame: CGRect, hasShadow: Bool, _ work: () -> Void) {
        isArranging = true
        defer { isArranging = false }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0
            self.hasShadow = hasShadow
            setFrame(frame, display: true)
            work()
        }
        if hasShadow { invalidateShadow() }
    }

    // MARK: Keyboard

    override func keyDown(with event: NSEvent) {
        if let command = TranslationCommand(event) { onCommand?(command) } else { super.keyDown(with: event) }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, event.modifierFlags.contains(.command), let command = TranslationCommand(event) else { return false }
        onCommand?(command)
        return true
    }

    override func flagsChanged(with event: NSEvent) { onOption?(event.modifierFlags.contains(.option)) }

    override func becomeKey() {
        super.becomeKey()
        onReturn?()
    }

    /// Nobody would tell that the key was let go.
    override func resignKey() {
        super.resignKey()
        onOption?(false)
    }
}

extension TranslationPanel: NSWindowDelegate {
    func windowDidMove(_ notification: Notification) { if !isArranging { onMove?() } }
}
