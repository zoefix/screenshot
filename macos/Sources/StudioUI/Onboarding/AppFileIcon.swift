import AppKit
import ScreenshotKit
import SwiftUI

/// The app as a file, to be dragged into the list of System Settings as if it came from the Finder.
struct AppFileIcon: NSViewRepresentable {
    func makeNSView(context: Context) -> AppFileIconView { AppFileIconView() }
    func updateNSView(_ view: AppFileIconView, context: Context) {}

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: AppFileIconView, context: Context) -> CGSize? {
        proposal.replacingUnspecifiedDimensions()
    }
}

final class AppFileIconView: NSImageView, NSDraggingSource {
    private let file = AppIdentity.appBundle.bundleURL

    init() {
        super.init(frame: .zero)
        image = NSWorkspace.shared.icon(forFile: file.path)
        imageScaling = .scaleProportionallyUpOrDown
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var mouseDownCanMoveWindow: Bool { false }
    /// The user comes from System Settings, so this window is usually not the active one.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .openHand) }
    /// Without this the drag never starts.
    override func mouseDown(with event: NSEvent) {}

    override func mouseDragged(with event: NSEvent) {
        let item = NSDraggingItem(pasteboardWriter: file as NSURL)
        item.setDraggingFrame(bounds, contents: image)
        beginDraggingSession(with: [item], event: event, source: self)
    }

    /// Never a move: dropped in the wrong place, the app has to stay where it is.
    func draggingSession(
        _ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext
    ) -> NSDragOperation { [.copy, .link, .generic] }
}
