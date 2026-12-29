import AppKit
import SwiftUI

extension NSWindow {
    private static let settingsFrameName = "Settings"

    /// The settings: a fixed width like System Settings, as tall as the user likes, and where the user left them.
    static func settings(_ content: some View) -> NSWindow {
        let host = NSHostingController(rootView: content)
        // The content limits the size of the window but never changes it.
        host.sizingOptions = [.minSize, .maxSize]
        let window = NSWindow(
            contentRect: CGRect(origin: .zero, size: SettingsView.size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.contentViewController = host
        window.toolbarStyle = .unified
        window.collectionBehavior = [.moveToActiveSpace, .fullScreenNone]
        window.behaveAsStudioWindow()
        window.setContentSize(SettingsView.size)
        if !window.setFrameUsingName(settingsFrameName) { window.center() }
        return window
    }

    /// SwiftUI adds the toolbar of the settings once they appear, and AppKit makes the window taller for it. The window
    /// keeps its frame instead, or it would grow a little each time it opens.
    func settleSettings(in frame: CGRect) {
        setFrame(frame, display: true)
        DispatchQueue.main.async { [self] in
            setFrame(frame, display: true)
            setFrameAutosaveName(Self.settingsFrameName)
        }
    }

    /// One calm window of a fixed size, without a visible title.
    static func dialog(_ content: some View, title: String, size: CGSize) -> NSWindow {
        let host = NSHostingController(rootView: content)
        host.sizingOptions = []
        host.sceneBridgingOptions = []
        let window = NSWindow(
            contentRect: CGRect(origin: .zero, size: size), styleMask: [.titled, .closable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.contentViewController = host
        window.title = title
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isMovableByWindowBackground = true
        window.standardWindowButton(.miniaturizeButton)?.isHidden = true
        window.standardWindowButton(.zoomButton)?.isHidden = true
        window.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        window.behaveAsStudioWindow()
        window.setContentSize(size)
        window.center()
        return window
    }

    private func behaveAsStudioWindow() {
        isReleasedWhenClosed = false
        isRestorable = false
        tabbingMode = .disallowed
    }
}
