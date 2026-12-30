import AppKit

extension NSWindow {
    /// For windows that people work in for a while. They may fill the screen, and they come to where the user is.
    func behaveAsWorkplace() {
        isReleasedWhenClosed = false
        isRestorable = false
        tabbingMode = .disallowed
        collectionBehavior = [.moveToActiveSpace, .fullScreenPrimary]
    }

    /// SwiftUI adds its toolbar once the window appears, and AppKit makes the window taller for it. It keeps its frame
    /// instead, or it would grow a little each time it opens.
    func settle(in frame: CGRect) {
        setFrame(frame, display: true)
        DispatchQueue.main.async { [self] in setFrame(frame, display: true) }
    }
}
