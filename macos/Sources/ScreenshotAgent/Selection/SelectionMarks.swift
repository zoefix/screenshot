import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// Marks drawn on the selection before it is finished. Exists from the first tool on, so a plain screenshot never pays
/// for it. The marks stay with what they were drawn on, even when the selection moves.
final class SelectionMarks {
    let controller: MarkController
    private let hosts: [(view: SelectionView, host: MarkHost)]
    private let frames: [Frame]

    init(views: [SelectionView], frames: [Frame], preferences: Preferences) {
        self.frames = frames
        let controller = MarkController(styles: MarkStyles(preferences))
        self.controller = controller
        hosts = views.map { view in (view, MarkHost(view: view, controller: controller) { view.insert(marks: $0, decoration: $1) }) }
        controller.textLine = { point in frames.first { $0.display.frame.contains(point) }?.textLine(at: point) }
        controller.onType = { [weak self] in self?.type($0) }
        controller.onInterrupt = { [weak self] in self?.endTyping() }
    }

    var isEmpty: Bool { controller.document.isEmpty() }
    /// A tool is chosen or something has been drawn, so clicks belong to the marks first.
    var isInUse: Bool { controller.tool != nil || !isEmpty }
    var isTyping: Bool { hosts.contains { $0.host.isTyping } }

    func show(_ rect: CGRect, cornerRadius: CGFloat) {
        for (view, host) in hosts {
            let area = rect.intersection(view.display.frame)
            let frame = frames.first { $0.display.id == view.display.id }
            let background = frame.map { MarkBackground(bitmap: $0.picture, origin: $0.display.frame.origin, scale: $0.display.scale) }
            host.show(background, area: area.isNull ? .zero : area, in: area.isNull ? .zero : view.local(area), cornerRadius: cornerRadius)
        }
    }

    func refresh() { for (_, host) in hosts { host.refresh() } }
    func endTyping() { for (_, host) in hosts { host.endTyping() } }
    func release() { for (_, host) in hosts { host.release() } }

    /// The editor opens on the display that shows most of the mark.
    private func type(_ id: UInt64) {
        guard let area = controller.document.selection()?.area.rect else { return }
        let center = CGPoint(x: area.midX, y: area.midY)
        (hosts.first { $0.view.display.frame.contains(center) } ?? hosts.first)?.host.type(id)
    }
}

private extension Frame {
    func textLine(at point: CGPoint) -> CGRect? {
        let pixel = display.pixel(at: point)
        guard let line = picture.read(nil, { PixelProbe.textLine(in: $0, scale: display.scale, x: pixel.x, y: pixel.y) }) else { return nil }
        return CGRect(
            x: display.frame.minX + CGFloat(line.x) / display.scale, y: display.frame.minY + CGFloat(line.y) / display.scale,
            width: CGFloat(line.width) / display.scale, height: CGFloat(line.height) / display.scale)
    }
}
