import AppKit
import Export
import ScreenshotKit

/// Images that stay on top of everything else until they are closed.
final class PinBoard {
    /// Copying and saving go the same way as for a new screenshot.
    var onDeliver: ((ImageDelivery.Order, @escaping @Sendable () async throws -> ImageContent) -> Void)?
    var style: () -> OutputStyle = { .transparent }

    private var panels: [PinPanel] = []
    private var grip: Any?

    var count: Int { panels.count }
    var hasHidden: Bool { panels.contains { !$0.isVisible } }

    /// Puts the image exactly where it was taken from.
    func pin(_ content: ImageContent) throws {
        // Only the pixels that are shown, not the whole display they came from.
        let isWhole = content.region.width == content.picture.width && content.region.height == content.picture.height
        let content = isWhole ? content : try content.cut()
        let panel = PinPanel(content)
        panel.onAction = { [weak self, weak panel] in if let panel { self?.perform($0, on: panel) } }
        panels.append(panel)
        panel.appear()
    }

    func closeAll() { panels.forEach(close) }

    func setHidden(_ isHidden: Bool) {
        for panel in panels { if isHidden { panel.orderOut(nil) } else { panel.orderFrontRegardless() } }
    }

    private func perform(_ action: PinPanel.Action, on panel: PinPanel) {
        switch action {
        case .copy: deliver(panel, saves: false)
        case .save: deliver(panel, saves: true)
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
