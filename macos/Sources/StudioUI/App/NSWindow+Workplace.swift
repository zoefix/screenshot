import AppKit

extension NSWindow {
    /// For windows that people work in for a while. They may fill the screen, and they come to where the user is.
    func behaveAsWorkplace() {
        isReleasedWhenClosed = false
        isRestorable = false
        tabbingMode = .disallowed
        collectionBehavior = [.moveToActiveSpace, .fullScreenPrimary]
    }

    /// Where the last window under this name was, or in the middle. In either case all of it is on the screen, which may be a small one now.
    func takePlace(_ size: CGSize, orThatOf name: NSWindow.FrameAutosaveName) {
        setContentSize(size)
        let isKnown = setFrameUsingName(name)
        guard let room = (screen ?? NSScreen.main)?.visibleFrame else { return center() }
        let fitting = frame.fitted(into: isKnown ? room : room.insetBy(dx: 16, dy: 0))
        if fitting != frame { setFrame(fitting, display: false) }
        if !isKnown { center() }
    }

    /// SwiftUI adds its toolbar once the window appears, and AppKit makes the window taller for it. It keeps its frame
    /// instead, or it would grow a little each time it opens.
    func settle(in frame: CGRect) {
        setFrame(frame, display: true)
        DispatchQueue.main.async { [self] in setFrame(frame, display: true) }
    }
}

extension CGRect {
    /// No larger than the other one, and inside of it.
    func fitted(into room: CGRect) -> CGRect {
        let size = CGSize(width: min(width, room.width), height: min(height, room.height))
        return CGRect(
            origin: CGPoint(x: min(max(minX, room.minX), room.maxX - size.width), y: min(max(minY, room.minY), room.maxY - size.height)), size: size)
    }
}
