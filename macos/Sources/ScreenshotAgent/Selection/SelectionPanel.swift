import AppKit
import ScreenshotKit

/// Covers one display while an area is being selected. Takes the keyboard without activating the app, so whatever the
/// user was doing stays as it was.
final class SelectionPanel: NSPanel {
    let content: SelectionView

    init(content: SelectionView, frame: CGRect, isLive: Bool) {
        self.content = content
        super.init(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = .screenSaver
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        animationBehavior = .none
        isOpaque = !isLive
        backgroundColor = isLive ? .clear : .black
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovable = false
        acceptsMouseMovedEvents = true
        // Only saying so makes a difference: whatever shines through a clear window would get the clicks otherwise.
        ignoresMouseEvents = false
        contentView = content
        setFrame(frame, display: false)
        setAccessibilityLabel(L("selection.window"))
    }

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }

    /// Borderless windows are otherwise kept below the menu bar.
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    // The keyboard falls back to the window when the button that had it goes away.
    override func keyDown(with event: NSEvent) { content.keyDown(with: event) }
    override func keyUp(with event: NSEvent) { content.keyUp(with: event) }
    override func flagsChanged(with event: NSEvent) { content.flagsChanged(with: event) }

    /// Command shortcuts reach the view before the app's menu gets a chance.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        // In a text the arrows move the caret, also with Command.
        let isForText = firstResponder is NSTextView && (KeyCode.left...KeyCode.up).contains(Int(event.keyCode))
        return !isForText && content.handleKey(event) || super.performKeyEquivalent(with: event)
    }
}
