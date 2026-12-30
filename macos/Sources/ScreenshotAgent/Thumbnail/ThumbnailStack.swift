import AppKit
import ScreenshotKit

/// The thumbnails in the corner of the screen, the newest at the bottom.
final class ThumbnailStack {
    weak var delivery: ImageDelivery?
    /// Takes over what needs more than the finished file.
    var onCapture: ((ThumbnailView.Action, Thumbnail) -> Void)?
    /// Called when a thumbnail is gone, with the capture it was for.
    var onGone: ((String) -> Void)?
    private let preferences: Preferences
    private let level: NSWindow.Level
    private var panels: [ThumbnailPanel] = []
    /// Several areas of one capture are said as one.
    private let arrival = LateAnnouncement(after: .milliseconds(150))

    init(preferences: Preferences, level: NSWindow.Level = .statusBar) {
        self.preferences = preferences
        self.level = level
    }

    var count: Int { panels.count }

    func add(_ thumbnail: Thumbnail) {
        let panel = ThumbnailPanel(thumbnail, seconds: preferences[Key.thumbnailSeconds].clamped(to: 2...60))
        panel.level = level
        panel.content.onAction = { [weak self, weak panel] in if let panel { self?.perform($0, on: panel) } }
        panels.insert(panel, at: 0)
        let area = (Desktop.screen(at: CGPoint(x: thumbnail.origin.midX, y: thumbnail.origin.midY)) ?? NSScreen.screens[0]).visibleFrame
        arrange(in: area, entering: panel)
        arrival.say { thumbnail.words }
    }

    func closeAll() { panels.forEach { remove($0) } }

    private func perform(_ action: ThumbnailView.Action, on panel: ThumbnailPanel) {
        switch action {
        case .copy:
            delivery?.copy(panel.thumbnail)
            panel.content.confirm(L("thumbnail.copied"))
            remove(panel, after: 0.7)
        case .save:
            Task {
                guard let file = await delivery?.save(panel.thumbnail) else { return }
                panel.content.confirm(L("thumbnail.saved"))
                panel.thumbnail.savedFile = file
                remove(panel, after: 0.9)
            }
        case .open:
            NSWorkspace.shared.open(panel.thumbnail.savedFile ?? panel.thumbnail.file)
            remove(panel)
        case .edit, .pin, .read, .translate:
            // Whoever takes over still needs the capture.
            onCapture?(action, panel.thumbnail)
            remove(panel, isGone: false)
        case .share:
            NSSharingServicePicker(items: [panel.thumbnail.file]).show(relativeTo: .zero, of: panel.content, preferredEdge: .minY)
        case .reveal: NSWorkspace.shared.activateFileViewerSelecting([panel.thumbnail.savedFile ?? panel.thumbnail.file])
        case .close, .dragged: remove(panel)
        }
    }

    private func remove(_ panel: ThumbnailPanel, after delay: Double = 0, isGone: Bool = true) {
        guard panels.contains(where: { $0 === panel }) else { return }
        panel.content.stopTimer()
        Task {
            if delay > 0 { try? await Task.sleep(for: .seconds(delay)) }
            guard let index = panels.firstIndex(where: { $0 === panel }) else { return }
            panels.remove(at: index)
            panel.leave(toRight: preferences[Key.thumbnailSide] == .right)
            if isGone, let capture = panel.thumbnail.capture { onGone?(capture) }
            if let area = (panels.first?.screen ?? NSScreen.main)?.visibleFrame { arrange(in: area, entering: nil) }
        }
    }

    private func arrange(in area: CGRect, entering: ThumbnailPanel?) {
        let frames = ThumbnailLayout.frames(
            for: panels.map { ThumbnailLayout.size(for: $0.thumbnail.size) }, in: area, onRight: preferences[Key.thumbnailSide] == .right)
        for panel in panels.dropFirst(frames.count) {
            panel.leave(toRight: preferences[Key.thumbnailSide] == .right)
            if let capture = panel.thumbnail.capture { onGone?(capture) }
        }
        panels = Array(panels.prefix(frames.count))
        for (panel, frame) in zip(panels, frames) {
            let target = frame.insetBy(dx: -ThumbnailLayout.shadow, dy: -ThumbnailLayout.shadow)
            if panel === entering { panel.enter(from: Desktop.flipped(panel.thumbnail.origin), to: target) } else { panel.glide(to: target) }
        }
    }
}
