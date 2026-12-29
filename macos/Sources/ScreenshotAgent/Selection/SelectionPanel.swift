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
        contentView = content
        setFrame(frame, display: false)
        setAccessibilityLabel(L("selection.window"))
    }

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }

    /// Borderless windows are otherwise kept below the menu bar.
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    /// Command shortcuts reach the view before the app's menu gets a chance.
    override func performKeyEquivalent(with event: NSEvent) -> Bool { content.handleKey(event) || super.performKeyEquivalent(with: event) }
}
