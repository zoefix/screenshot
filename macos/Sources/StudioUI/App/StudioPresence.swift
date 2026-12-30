import AppKit

/// Whether Studio has an icon in the Dock and a menu bar like other apps. It has them only while somebody works in it.
final class StudioPresence {
    /// One window may close because another one opens, and the icon must not blink then.
    private static let patience = Duration.milliseconds(600)

    private var leaving: Task<Void, Never>?

    /// Before a window opens that somebody will work in.
    func appear() {
        leaving?.cancel()
        leaving = nil
        guard NSApp.activationPolicy() != .regular else { return }
        let isActive = NSApp.isActive
        NSApp.setActivationPolicy(.regular)
        // The system shows the menu bar of an app when that becomes active, but this one already is.
        guard isActive else { return }
        NSMenu.setMenuBarVisible(false)
        DispatchQueue.main.async { NSMenu.setMenuBarVisible(true) }
    }

    /// After the last such window has closed. `rest` are the windows that are still open by then.
    func disappear(leaving rest: @escaping () -> [NSWindow]) {
        leaving?.cancel()
        leaving = Task {
            guard (try? await Task.sleep(for: Self.patience)) != nil else { return }
            hideIcon(keeping: rest())
        }
    }

    private func hideIcon(keeping windows: [NSWindow]) {
        let key = NSApp.isActive ? NSApp.keyWindow : nil
        // Along with the icon the system would hide the windows, and give the keyboard to another app.
        for window in windows { window.canHide = false }
        NSApp.setActivationPolicy(.accessory)
        DispatchQueue.main.async {
            for window in windows { window.canHide = true }
            guard let key else { return }
            NSApp.activate()
            key.makeKeyAndOrderFront(nil)
        }
    }
}
