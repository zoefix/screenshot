import AppKit
import ScreenshotKit
import SwiftUI

/// The window of one movie. The menu bar reaches its buttons here.
final class MovieWindow: NSWindow {
    private static let frameName = "Movie"

    let model: MovieModel

    /// As large as the last one was, and not right on top of another one that is open.
    init(_ model: MovieModel, _ content: some View, beside other: NSWindow?) {
        self.model = model
        super.init(
            contentRect: CGRect(origin: .zero, size: MovieView.size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        let host = NSHostingController(rootView: content)
        host.sizingOptions = [.minSize]
        contentViewController = host
        title = model.file.deletingPathExtension().lastPathComponent
        representedURL = model.file
        toolbarStyle = .unified
        behaveAsWorkplace()
        setContentSize(MovieView.size)
        if !setFrameUsingName(Self.frameName) { center() }
        if let other { cascadeTopLeft(from: other.cascadeTopLeft(from: .zero)) }
    }

    /// By hand, because the system remembers the frame of only one window under the same name.
    func rememberFrame() {
        if !styleMask.contains(.fullScreen) { saveFrame(usingName: Self.frameName) }
    }
}
