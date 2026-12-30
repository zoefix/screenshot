import AppKit
import ScreenshotKit

/// Counts down before something happens. Escape stops it; a click, Space and Return may skip the rest.
final class Countdown {
    private let label = NSTextField.plain(size: 64, weight: .semibold, digits: true, color: .white)
    private let panel: CountdownPanel
    private var ticking: Task<Void, Never>?
    private var finish: ((Bool) -> Void)?

    /// `center` is in desktop points; without it the countdown is in the middle of the screen with the pointer.
    init(seconds: Int, center: CGPoint? = nil, clickSkips: Bool = false, onFinish: @escaping (Bool) -> Void) {
        finish = onFinish
        label.alignment = .center
        label.setAccessibilityLabel(L("capture.countdown"))
        label.widthAnchor.constraint(equalToConstant: 96).isActive = true
        let glass = GlassView(label, insets: NSEdgeInsets(top: 20, left: 12, bottom: 20, right: 12), cornerRadius: 34, isDark: true)
        glass.appearance = NSAppearance(named: .darkAqua)
        let size = CGSize(width: 120, height: 120)
        let area = (Desktop.screen(at: Desktop.pointer) ?? NSScreen.screens[0]).frame
        let middle = center.map(Desktop.flipped) ?? CGPoint(x: area.midX, y: area.midY)
        panel = CountdownPanel(
            contentRect: CGRect(x: middle.x - size.width / 2, y: middle.y - size.height / 2, width: size.width, height: size.height),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.contentView = glass
        panel.level = .screenSaver
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]
        panel.onCancel = { [weak self] in self?.cancel() }
        panel.onClick = { [weak self] in self?.end(clickSkips) }
        panel.onSkip = { [weak self] in if clickSkips { self?.end(true) } }
        panel.orderFrontRegardless()
        panel.makeKey()
        Announcement.say(L("capture.countdown") + ": " + String(seconds))
        ticking = Task { [weak self] in
            for remaining in stride(from: seconds, to: 0, by: -1) {
                self?.label.stringValue = String(remaining)
                try? await Task.sleep(for: .seconds(1))
                if Task.isCancelled { return }
            }
            self?.end(true)
        }
    }

    func cancel() { end(false) }

    private func end(_ finished: Bool) {
        guard let finish else { return }
        self.finish = nil
        ticking?.cancel()
        panel.close()
        finish(finished)
    }
}

private final class CountdownPanel: NSPanel {
    var onCancel: (() -> Void)?
    var onClick: (() -> Void)?
    var onSkip: (() -> Void)?
    override var canBecomeKey: Bool { true }
    override func cancelOperation(_ sender: Any?) { onCancel?() }
    override func mouseDown(with event: NSEvent) { onClick?() }
    override func keyDown(with event: NSEvent) {
        switch Int(event.keyCode) {
        case KeyCode.escape: onCancel?()
        case KeyCode.space, KeyCode.returnKey, KeyCode.enter: onSkip?()
        default: break
        }
    }
}
