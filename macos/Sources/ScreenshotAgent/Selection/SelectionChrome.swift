import AppKit
import ScreenshotKit

/// Everything that floats around the selection: loupe, size, tools and hints.
final class SelectionChrome {
    let bar: SelectionBar
    private let loupe = Loupe()
    private let sizeLabel = NSTextField.plain(size: 12.5, weight: .semibold, digits: true, color: .white)
    private lazy var badge = GlassView(sizeLabel, insets: NSEdgeInsets(top: 6, left: 12, bottom: 6, right: 12), cornerRadius: 14)
    private let hints: KeyHints
    private var caption: KeyHints?
    private let showsHints: Bool

    init(style: OutputStyle, showsHints: Bool) {
        bar = SelectionBar(style: style)
        self.showsHints = showsHints
        hints = KeyHints([
            ("↩", L("action.copy")), ("S", L("action.save")), ("F", L("selection.hint.style")), ("esc", L("action.cancel")),
        ])
        badge.appearance = NSAppearance(named: .darkAqua)
        bar.onDescribe = { [weak self] in self?.describe($0) }
    }

    // MARK: Loupe

    /// Returns the text of the color under the pointer.
    func showLoupe(_ frame: Frame, at point: CGPoint, in view: SelectionView, notation: ColorFormat) -> String? {
        let pixel = frame.display.pixel(at: point)
        let position = CGPoint(x: point.x - view.display.frame.minX, y: point.y - view.display.frame.minY)
        move(loupe, into: view)
        withoutAnimation { loupe.frame.origin = Placement.loupe(size: Loupe.size, at: position, in: view.bounds) }
        return withoutAnimation { loupe.show(frame, x: pixel.x, y: pixel.y, notation: notation) }
    }

    func hideLoupe() { loupe.removeFromSuperview() }

    // MARK: Size

    func showSize(_ pixels: CGSize, around area: CGRect, in view: SelectionView) {
        sizeLabel.stringValue = "\(Int(pixels.width)) × \(Int(pixels.height))"
        let size = badge.fittingSize
        move(badge, into: view)
        badge.frame = CGRect(origin: Placement.badge(size: size, around: area, in: view.usableBounds), size: size)
    }

    func hideSize() { badge.removeFromSuperview() }

    // MARK: Tools

    func showBar(around area: CGRect, in view: SelectionView) {
        let size = bar.fittingSize, isNew = bar.superview !== view
        move(bar, into: view)
        let origin = Placement.toolbar(size: size, around: area, in: view.usableBounds)
        bar.frame = CGRect(origin: origin, size: size)
        placeCaption(in: view)
        guard isNew, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else { return }
        bar.alphaValue = 0
        bar.frame.origin.y = origin.y + 6
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.22
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            bar.animator().alphaValue = 1
            bar.animator().frame.origin = origin
        }
    }

    func hideBar() {
        bar.removeFromSuperview()
        caption?.removeFromSuperview()
        hints.removeFromSuperview()
    }

    func contains(_ point: CGPoint, in view: SelectionView) -> Bool {
        bar.superview === view && bar.frame.insetBy(dx: -4, dy: -4).contains(point)
    }

    func release() {
        loupe.release()
        [loupe, badge, bar].forEach { $0.removeFromSuperview() }
    }

    /// The line below the tools names the button under the pointer, and otherwise the keys while they are new.
    private func describe(_ button: (key: String, label: String)?) {
        caption?.removeFromSuperview()
        caption = button.map { KeyHints([$0]) }
        if let view = bar.superview as? SelectionView { placeCaption(in: view) }
    }

    private func placeCaption(in view: SelectionView) {
        guard let line = caption ?? (showsHints ? hints : nil) else { return }
        if line !== hints { hints.removeFromSuperview() }
        move(line, into: view)
        let size = line.fittingSize
        let below = bar.frame.maxY + 14
        let y = below + size.height <= view.bounds.maxY - 6 ? below : bar.frame.minY - 14 - size.height
        line.frame = CGRect(x: (bar.frame.midX - size.width / 2).rounded(), y: y, width: size.width, height: size.height)
    }

    private func move(_ item: NSView, into view: SelectionView) {
        if item.superview !== view { view.addSubview(item) }
    }

    private func withoutAnimation<Result>(_ body: () -> Result) -> Result {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        return body()
    }
}

extension SelectionView {
    /// The part of the display that no camera housing covers.
    var usableBounds: CGRect {
        guard let insets = window?.screen?.safeAreaInsets else { return bounds }
        return CGRect(x: insets.left, y: insets.top, width: bounds.width - insets.left - insets.right, height: bounds.height - insets.top - insets.bottom)
    }
}
