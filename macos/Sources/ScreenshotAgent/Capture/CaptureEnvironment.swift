import AppKit

/// A display and the window that covers it while selecting.
struct SelectionScreen: Equatable {
    var display: Display
    /// In screen coordinates, y growing up.
    var windowFrame: CGRect

    init(display: Display, windowFrame: CGRect) {
        self.display = display
        self.windowFrame = windowFrame
    }

    init(_ screen: NSScreen) { self.init(display: screen.display, windowFrame: screen.frame) }
}

/// What a capture needs to know about the outside. Checks replace it with a small stage of their own.
struct CaptureEnvironment {
    var screens: () -> [SelectionScreen]
    var pointer: () -> CGPoint
    var present: (SelectionPanel, _ isActive: Bool) -> Void

    static let system = CaptureEnvironment(
        screens: { NSScreen.screens.map { SelectionScreen($0) } },
        pointer: { Desktop.pointer },
        present: { panel, isActive in
            panel.orderFrontRegardless()
            guard isActive else { return }
            panel.makeKey()
            panel.makeFirstResponder(panel.content)
        })
}
