import AppKit
import Canvas
import ScreenshotKit
import SwiftUI

/// The image with its marks and its look, in a view that scrolls and zooms.
struct EditorCanvas: NSViewRepresentable {
    let model: EditorModel
    let look: OutputLook

    func makeNSView(context: Context) -> EditorScrollView { EditorScrollView(model) }

    func updateNSView(_ view: EditorScrollView, context: Context) {
        // Whatever is read here brings SwiftUI back when it changes.
        _ = (model.phase, model.revision, model.zoom, model.crop?.model)
        view.canvas.show(model.text)
        view.canvas.look = look
        view.canvas.arrange()
    }

    static func dismantleNSView(_ view: EditorScrollView, coordinator: ()) { view.canvas.release() }
}

final class EditorScrollView: NSScrollView {
    let canvas: EditorCanvasView

    init(_ model: EditorModel) {
        canvas = EditorCanvasView(model)
        super.init(frame: .zero)
        documentView = canvas
        drawsBackground = true
        backgroundColor = .underPageBackgroundColor
        hasVerticalScroller = true
        hasHorizontalScroller = true
        autohidesScrollers = true
        automaticallyAdjustsContentInsets = false
        // The canvas keeps the marks sharp by drawing them again, which magnification would not.
        allowsMagnification = false
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        canvas.arrange()
    }

    override func magnify(with event: NSEvent) {
        canvas.zoom(by: 1 + event.magnification, around: event, isSettled: event.phase == .ended || event.phase == .cancelled)
    }

    override func scrollWheel(with event: NSEvent) {
        guard event.modifierFlags.contains(.command) else { return super.scrollWheel(with: event) }
        let amount = event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / 200 : event.scrollingDeltaY / 12
        canvas.zoom(by: 1 + amount.clamped(-0.5, 0.5), around: event, isSettled: !event.hasPreciseScrollingDeltas || event.phase == .ended)
    }

    /// Two taps with two fingers: closer, and back to everything.
    override func smartMagnify(with event: NSEvent) {
        if canvas.isFitted { canvas.zoom(to: 1, around: event) } else { canvas.fit() }
    }
}
