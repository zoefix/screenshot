import AppKit
import Canvas
import ScreenshotKit
import SwiftUI

/// The window of one capture that is being edited. The menu bar reaches the editor here.
final class EditorWindow: NSWindow {
    private static let frameName = "Editor"

    let model: EditorModel

    /// As large as the last one was, and not right on top of another one that is open.
    init(_ model: EditorModel, _ content: some View, beside other: NSWindow?) {
        self.model = model
        super.init(
            contentRect: CGRect(origin: .zero, size: EditorView.size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered,
            defer: false)
        let host = NSHostingController(rootView: content)
        host.sizingOptions = [.minSize]
        contentViewController = host
        title = model.entry.appName ?? L("editor.title")
        toolbarStyle = .unified
        behaveAsWorkplace()
        setContentSize(EditorView.size)
        if !setFrameUsingName(Self.frameName) { center() }
        if let other { cascadeTopLeft(from: other.cascadeTopLeft(from: .zero)) }
    }

    /// By hand, because the system remembers the frame of only one window under the same name.
    func rememberFrame() {
        if !styleMask.contains(.fullScreen) { saveFrame(usingName: Self.frameName) }
    }

    /// What somebody is typing right now becomes part of the image, just as if they had pressed Escape.
    func endTyping() {
        let end = #selector(NSResponder.cancelOperation(_:))
        if let text = firstResponder as? NSTextView, text.responds(to: end) { text.doCommand(by: end) }
    }

    // MARK: Commands of the menu bar

    @objc func saveImage(_ sender: Any?) { press("s", code: 1) }
    @objc func copyImage(_ sender: Any?) { press("c", code: 8) }
    @objc func copyText(_ sender: Any?) { model.toggleText() }

    @objc func translateImage(_ sender: Any?) {
        endTyping()
        model.onTranslate?()
    }

    /// The button that copies the image knows ⌘C as well, but text that is selected comes first.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
        if let text = firstResponder as? PictureTextView, text.selectedText != nil, modifiers == .command, event.keyCode == 8 {
            text.copy(nil)
            return true
        }
        return super.performKeyEquivalent(with: event)
    }

    @objc func zoomIn(_ sender: Any?) { model.zoom = min(model.shownZoom * 1.25, 8) }
    @objc func zoomOut(_ sender: Any?) { model.zoom = max(model.shownZoom / 1.25, 0.05) }
    @objc func zoomToActualSize(_ sender: Any?) { model.zoom = 1 }
    @objc func zoomToFit(_ sender: Any?) { model.zoom = nil }

    /// The buttons in the toolbar of the editor know these keys, and they say what came of it.
    private func press(_ key: String, code: UInt16) {
        endTyping()
        let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: .command, timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: windowNumber, context: nil, characters: key, charactersIgnoringModifiers: key,
            isARepeat: false, keyCode: code)
        if let event { _ = performKeyEquivalent(with: event) }
    }

    override func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(saveImage(_:)), #selector(copyImage(_:)), #selector(copyText(_:)), #selector(translateImage(_:)):
            model.phase == .ready && model.crop == nil
        case #selector(zoomIn(_:)), #selector(zoomOut(_:)), #selector(zoomToActualSize(_:)), #selector(zoomToFit(_:)):
            model.phase == .ready
        default: super.validateMenuItem(item)
        }
    }
}
