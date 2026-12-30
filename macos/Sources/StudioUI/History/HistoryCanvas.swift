import AppKit
import Canvas
import ScreenshotKit
import SwiftUI

/// The capture that is shown large.
struct HistoryCanvas: NSViewRepresentable {
    let model: HistoryModel

    func makeNSView(context: Context) -> HistoryCanvasView { HistoryCanvasView(model) }
    func updateNSView(_ view: HistoryCanvasView, context: Context) { view.update() }
}

/// Fits a capture into the window. It can be looked at closer, a long one scrolls, and the arrow keys go to the next.
final class HistoryCanvasView: NSScrollView {
    private static let margin: CGFloat = 28
    /// Compared with the size it had on the screen.
    private static let closest: CGFloat = 4

    private let model: HistoryModel
    private let page: HistoryPage
    private var shown: String?
    /// The picture of another capture begins at its top left corner.
    private var isFresh = true
    /// Points in the window for each point of the image, before anybody has zoomed.
    private var fitting: CGFloat = 1

    init(_ model: HistoryModel) {
        self.model = model
        page = HistoryPage(model)
        super.init(frame: .zero)
        documentView = page
        drawsBackground = false
        hasVerticalScroller = true
        hasHorizontalScroller = true
        autohidesScrollers = true
        automaticallyAdjustsContentInsets = false
        allowsMagnification = true
        minMagnification = 1
        NotificationCenter.default.addObserver(
            self, selector: #selector(hasZoomed), name: NSScrollView.didEndLiveMagnifyNotification, object: self)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    // MARK: Following the model

    /// Whatever is read here brings SwiftUI back when it changes.
    func update() {
        let viewer = model.viewer, picture = viewer.picture
        // Once it is closed, the picture stays until it has faded away.
        guard let entry = viewer.entry else { return }
        if entry.id != shown {
            shown = entry.id
            isFresh = true
            magnification = 1
            page.describe(entry)
        }
        if picture != nil || isFresh { page.show(picture, of: entry) }
        page.show(viewer.text)
        arrange()
        if isFresh, picture != nil {
            isFresh = false
            contentView.scroll(to: .zero)
            reflectScrolledClipView(contentView)
        }
    }

    override func layout() {
        super.layout()
        arrange()
    }

    private func arrange() {
        let room = contentSize, margin = Self.margin
        let inner = CGSize(width: room.width - 2 * margin, height: room.height - 2 * margin)
        guard inner.width > 0, inner.height > 0 else { return }
        if let size = model.viewer.picture?.size, let entry = model.viewer.entry {
            let across = inner.width / size.width, down = inner.height / size.height
            fitting = min(1, entry.kind == .long ? max(across, down) : min(across, down))
            maxMagnification = max(1, Self.closest / fitting)
            page.arrange(CGSize(width: size.width * fitting, height: size.height * fitting), margin: margin, room: room)
        }
        tellRoom(inner)
    }

    /// How sharp the picture has to be. In steps, so that it is not made again for every little change.
    private func tellRoom(_ inner: CGSize) {
        let density = (window?.backingScaleFactor ?? 2) * magnification, step: CGFloat = 128, viewer = model.viewer
        let room = CGSize(
            width: (inner.width * density / step).rounded(.up) * step,
            height: (inner.height * density / step).rounded(.up) * step)
        guard window != nil, room != viewer.room else { return }
        // Not while SwiftUI is still working on the window.
        DispatchQueue.main.async { viewer.room = room }
    }

    // MARK: Zoom

    @objc private func hasZoomed(_ notification: Notification) { arrange() }

    private func zoom(to magnification: CGFloat) {
        let bounds = contentView.bounds, magnification = magnification.clamped(minMagnification, maxMagnification)
        setMagnification(magnification, centeredAt: CGPoint(x: bounds.midX, y: bounds.midY))
        arrange()
    }

    // The menu sends these to whatever has the keyboard.

    @objc func zoomIn(_ sender: Any?) { zoom(to: magnification * 1.25) }
    @objc func zoomOut(_ sender: Any?) { zoom(to: magnification / 1.25) }
    @objc func zoomToFit(_ sender: Any?) { zoom(to: 1) }
    @objc func zoomToActualSize(_ sender: Any?) { zoom(to: 1 / fitting) }
    @objc func copy(_ sender: Any?) { model.perform(.copy) }
    @objc func delete(_ sender: Any?) { model.perform(.delete) }
    @objc override func selectAll(_ sender: Any?) { page.text?.selectAll(sender) }

    // MARK: Keyboard

    override var acceptsFirstResponder: Bool { true }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        window?.makeFirstResponder(self)
    }

    /// About the text that is selected, or else about the whole capture.
    override func showContextMenuForSelection(_ sender: Any?) {
        if let text = page.text, text.selectedText != nil { return text.showContextMenuForSelection(sender) }
        HistoryMenu.make(for: model).popUp(positioning: nil, at: CGPoint(x: bounds.midX, y: bounds.midY), in: self)
    }

    override func keyDown(with event: NSEvent) {
        let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
        // Into the text. What Tab cannot do there comes back here, and is for the window.
        if event.keyCode == 48, modifiers.isSubset(of: .shift), let text = page.text, text.hasContent, window?.firstResponder !== text {
            window?.makeFirstResponder(text)
            return text.keyDown(with: event)
        }
        guard modifiers.isEmpty || (modifiers == .command && event.keyCode == 51)
        else { return super.keyDown(with: event) }
        let isFirst = !event.isARepeat, page = contentView.bounds.size
        switch event.keyCode {
        case 53 where self.page.text?.selectedText != nil: self.page.text?.clearSelection()
        case 53 where model.viewer.text.isLit: model.viewer.text.isLit = false
        case 49, 53: if isFirst { model.endViewing() }
        case 31: if isFirst { model.perform(.read) }
        case 17: if isFirst { model.perform(.translate) }
        case 36, 76: if isFirst { model.perform(.edit) }
        case 51, 117: if isFirst { model.perform(.delete) }
        case 123: step(-1)
        case 124: step(1)
        case 126: if !scroll(by: -0.15 * page.height, orSideways: -0.15 * page.width) { step(-1) }
        case 125: if !scroll(by: 0.15 * page.height, orSideways: 0.15 * page.width) { step(1) }
        case 116: _ = scroll(by: -0.9 * page.height, orSideways: -0.9 * page.width)
        case 121: _ = scroll(by: 0.9 * page.height, orSideways: 0.9 * page.width)
        case 115: _ = scroll(by: -.greatestFiniteMagnitude, orSideways: -.greatestFiniteMagnitude)
        case 119: _ = scroll(by: .greatestFiniteMagnitude, orSideways: .greatestFiniteMagnitude)
        default: super.keyDown(with: event)
        }
    }

    private func step(_ distance: Int) {
        if !model.step(distance) { NSSound.beep() }
    }

    /// Sideways if there is nothing more above or below. False when all of the capture can be seen.
    private func scroll(by distance: CGFloat, orSideways sideways: CGFloat) -> Bool {
        let shown = contentView.bounds, whole = page.frame
        let isTall = whole.height > shown.height + 1, isWide = whole.width > shown.width + 1
        guard isTall || isWide else { return false }
        var place = shown.origin
        if isTall {
            place.y = (place.y + distance).clamped(0, whole.height - shown.height)
        } else {
            place.x = (place.x + sideways).clamped(0, whole.width - shown.width)
        }
        contentView.scroll(to: place)
        reflectScrolledClipView(contentView)
        return true
    }
}

extension HistoryCanvasView: NSMenuItemValidation {
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(zoomIn(_:)): magnification < maxMagnification
        case #selector(zoomOut(_:)): magnification > minMagnification
        case #selector(selectAll(_:)): page.text?.hasText == true
        default: true
        }
    }
}
