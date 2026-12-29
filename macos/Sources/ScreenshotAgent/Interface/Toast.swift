import AppKit

/// A short message at the bottom of the screen that goes away by itself.
enum Toast {
    private static var panel: NSPanel?
    private static var dismissal: Task<Void, Never>?

    static func show(_ message: String, symbol: String, seconds: Double = 2) {
        dismiss()
        let icon = NSImageView(image: NSImage(systemSymbolName: symbol, accessibilityDescription: nil) ?? NSImage())
        icon.symbolConfiguration = .init(pointSize: 14, weight: .semibold)
        let label = NSTextField.plain(size: 13.5, weight: .medium)
        label.stringValue = message
        label.maximumNumberOfLines = 3
        label.lineBreakMode = .byWordWrapping
        label.preferredMaxLayoutWidth = 420
        let row = NSStackView(views: [icon, label])
        row.spacing = 9
        let glass = GlassView(row, insets: NSEdgeInsets(top: 12, left: 18, bottom: 12, right: 20), cornerRadius: 22)
        let size = glass.fittingSize
        guard let screen = Desktop.screen(at: Desktop.pointer) else { return }
        let area = screen.visibleFrame
        let panel = NSPanel(
            contentRect: CGRect(x: (area.midX - size.width / 2).rounded(), y: area.minY + 72, width: size.width, height: size.height),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = .statusBar
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = true
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        panel.contentView = glass
        panel.alphaValue = 0
        panel.orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.18; panel.animator().alphaValue = 1 }
        self.panel = panel
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [.announcement: message])
        dismissal = Task {
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            await NSAnimationContext.runAnimationGroup { $0.duration = 0.25; panel.animator().alphaValue = 0 }
            if self.panel === panel { dismiss() }
        }
    }

    private static func dismiss() {
        dismissal?.cancel()
        dismissal = nil
        panel?.close()
        panel = nil
    }
}
