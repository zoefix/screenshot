import AppKit
import Export
import ScreenshotKit

/// Images that stay on top of everything else until they are closed.
final class PinBoard {
    /// Copying and saving go the same way as for a new screenshot.
    var onDeliver: ((ImageDelivery.Order, @escaping @Sendable () async throws -> ImageContent) -> Void)?
    var style: () -> OutputStyle = { .transparent }
    /// Gets a pin whose text is wanted in another language.
    var onTranslate: ((PinPanel) -> Void)?

    private let reader: any TextReading
    private var panels: [PinPanel] = []
    private var grip: Any?

    init(reader: any TextReading) { self.reader = reader }

    var count: Int { panels.count }
    var hasHidden: Bool { panels.contains { !$0.isVisible } }

    /// Puts the image exactly where it was taken from, or at `place` on the desktop. `apps` are the bundle identifiers of those
    /// in the picture, and `appName` is the name of the first one.
    func pin(_ content: ImageContent, at place: CGPoint? = nil, apps: [String] = [], appName: String? = nil) throws {
        let panel = PinPanel(try fitting(content, at: place ?? content.origin))
        panel.apps = apps
        panel.appName = appName
        panel.onAction = { [weak self, weak panel] in if let panel { self?.perform($0, on: panel) } }
        panel.onText = { [weak self] in self?.copy($0) }
        panels.append(panel)
        panel.appear()
        Announcement.say(L("pin.name"))
    }

    /// Only the pixels that are shown, not the whole display they came from, and nothing larger than the screen.
    private func fitting(_ content: ImageContent, at place: CGPoint) throws -> ImageContent {
        let room = (Desktop.screen(at: place)?.visibleFrame.size ?? content.size), size = content.size
        let factor = min(1, room.width / size.width, room.height / size.height)
        let isWhole = content.region.width == content.picture.width && content.region.height == content.picture.height
        var result = factor < 1 ? try content.shrunk(by: factor) : isWhole ? content : try content.cut()
        // Fewer pixels at the same number per point: it gets smaller, not coarser.
        result.scale = content.scale
        result.origin = place
        return result
    }

    func closeAll() { panels.forEach(close) }

    func setHidden(_ isHidden: Bool) {
        for panel in panels { if isHidden { panel.orderOut(nil) } else { panel.orderFrontRegardless() } }
    }

    private func perform(_ action: PinPanel.Action, on panel: PinPanel) {
        switch action {
        case .copy: deliver(panel, saves: false)
        case .save: deliver(panel, saves: true)
        case .read: read(panel)
        case .translate: onTranslate?(panel)
        case .close: close(panel)
        case .closeAll: closeAll()
        case .clickThrough:
            panel.isClickThrough.toggle()
            watchForGrip()
        }
    }

    private func deliver(_ panel: PinPanel, saves: Bool) {
        let content = panel.content
        onDeliver?(ImageDelivery.Order(style: style(), saves: saves, copies: !saves, place: Desktop.flipped(panel.frame))) { content }
    }

    /// All of the text is on the clipboard at once, and a part of it can be selected right in the picture.
    private func read(_ panel: PinPanel) {
        guard !panel.isReading else { return panel.endReading() }
        let content = panel.content, region = content.region
        let job = ReadJob(
            region: CGRect(x: region.x, y: region.y, width: region.width, height: region.height), scale: content.scale, findsWords: true)
        panel.beginReading()
        Task { [reader] in
            let result = try? await reader.read(content.picture, job: job)
            guard panel.isReading else { return }
            guard let result, !result.blocks.isEmpty || !result.codes.isEmpty else {
                panel.endReading()
                return Toast.show(L(result == nil ? "read.failed" : "read.nothing"), symbol: "text.viewfinder")
            }
            panel.show(PictureText(result))
            copy(result.text.isEmpty ? result.codes.map(\.text).joined(separator: "\n") : result.text)
        }
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        Toast.show(L("read.copied"), symbol: "text.viewfinder")
    }

    private func close(_ panel: PinPanel) {
        panels.removeAll { $0 === panel }
        panel.disappear()
        watchForGrip()
    }

    /// A pin that lets clicks through cannot ask for them back. Moving the pointer over it with Option held does. Only
    /// the movement of the mouse is watched, which needs no permission, and only while there is such a pin.
    private func watchForGrip() {
        let isNeeded = panels.contains(where: \.isClickThrough)
        if isNeeded, grip == nil {
            grip = NSEvent.addGlobalMonitorForEvents(matching: .mouseMoved) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard NSEvent.modifierFlags.contains(.option) else { return }
                    let pointer = NSEvent.mouseLocation
                    self?.panels.last { $0.isClickThrough && $0.isVisible && $0.frame.contains(pointer) }?.isClickThrough = false
                    self?.watchForGrip()
                }
            }
        } else if !isNeeded, let monitor = grip {
            NSEvent.removeMonitor(monitor)
            grip = nil
        }
    }
}
