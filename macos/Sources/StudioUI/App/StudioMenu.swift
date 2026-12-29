import AppKit
import ScreenshotKit

/// The main menu. An accessory app does not show it, but its keyboard shortcuts work.
enum StudioMenu {
    static func make() -> NSMenu {
        let bar = NSMenu()
        add(AppIdentity.name, to: bar, [
            item("studio.menu.quit", #selector(NSApplication.terminate(_:)), "q"),
        ])
        add(L("studio.menu.file"), to: bar, [
            item("studio.menu.closeWindow", #selector(NSWindow.performClose(_:)), "w"),
        ])
        add(L("studio.menu.edit"), to: bar, [
            item("studio.menu.undo", Selector(("undo:")), "z"),
            item("studio.menu.redo", Selector(("redo:")), "Z"),
            .separator(),
            item("studio.menu.cut", #selector(NSText.cut(_:)), "x"),
            item("action.copy", #selector(NSText.copy(_:)), "c"),
            item("studio.menu.paste", #selector(NSText.paste(_:)), "v"),
            item("studio.menu.selectAll", #selector(NSText.selectAll(_:)), "a"),
            .separator(),
            item("studio.menu.find", #selector(StudioWindows.findSetting(_:)), "f"),
        ])
        add(L("studio.menu.window"), to: bar, [
            item("studio.menu.minimize", #selector(NSWindow.performMiniaturize(_:)), "m"),
        ])
        return bar
    }

    private static func add(_ title: String, to bar: NSMenu, _ items: [NSMenuItem]) {
        let menu = NSMenu(title: title)
        for item in items { menu.addItem(item) }
        let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        holder.submenu = menu
        bar.addItem(holder)
    }

    private static func item(_ key: String, _ action: Selector, _ keyEquivalent: String) -> NSMenuItem {
        NSMenuItem(title: L(key), action: action, keyEquivalent: keyEquivalent)
    }
}
