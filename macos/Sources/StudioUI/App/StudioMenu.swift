import AppKit
import ScreenshotKit

/// The main menu. While Studio is only an accessory nobody sees it, but its keyboard shortcuts work.
enum StudioMenu {
    static func make(for windows: StudioWindows) -> NSMenu {
        let bar = NSMenu(), services = NSMenu()
        NSApp.servicesMenu = services
        add(AppIdentity.name, to: bar, [
            entry(L("studio.menu.about", AppIdentity.name), #selector(StudioWindows.showAbout(_:)), of: windows),
            .separator(),
            entry(L("menu.settings"), #selector(StudioWindows.showSettings(_:)), ",", of: windows),
            .separator(),
            submenu(L("studio.menu.services"), services),
            .separator(),
            entry(L("studio.menu.hide", AppIdentity.name), #selector(NSApplication.hide(_:)), "h"),
            entry(
                L("studio.menu.hideOthers"), #selector(NSApplication.hideOtherApplications(_:)), "h",
                [.command, .option]),
            entry(L("studio.menu.showAll"), #selector(NSApplication.unhideAllApplications(_:))),
            .separator(),
            entry(L("studio.menu.quit"), #selector(NSApplication.terminate(_:)), "q"),
        ])
        add(L("studio.menu.file"), to: bar, [
            entry(L("studio.menu.openHistory"), #selector(StudioWindows.showHistory(_:)), "o", of: windows),
            .separator(),
            entry(L("studio.menu.closeWindow"), #selector(NSWindow.performClose(_:)), "w"),
            entry(L("action.save"), #selector(EditorWindow.saveImage(_:)), "s"),
            entry(L("studio.menu.copyImage"), #selector(EditorWindow.copyImage(_:)), "c", [.command, .shift]),
            entry(L("history.read"), #selector(EditorWindow.copyText(_:)), "c", [.command, .option]),
            entry(L("selection.translate"), #selector(EditorWindow.translateImage(_:)), "t", [.command, .shift]),
        ])
        add(L("studio.menu.edit"), to: bar, [
            entry(L("studio.menu.undo"), Selector(("undo:")), "z"),
            entry(L("studio.menu.redo"), Selector(("redo:")), "z", [.command, .shift]),
            .separator(),
            entry(L("studio.menu.cut"), #selector(NSText.cut(_:)), "x"),
            entry(L("action.copy"), #selector(NSText.copy(_:)), "c"),
            entry(L("studio.menu.paste"), #selector(NSText.paste(_:)), "v"),
            entry(L("history.delete"), #selector(NSText.delete(_:))),
            entry(L("studio.menu.selectAll"), #selector(NSText.selectAll(_:)), "a"),
            .separator(),
            entry(L("studio.menu.find"), #selector(StudioWindows.find(_:)), "f"),
        ])
        add(L("studio.menu.view"), to: bar, [
            entry(L("editor.zoom.in"), #selector(EditorWindow.zoomIn(_:)), "+"),
            entry(L("editor.zoom.out"), #selector(EditorWindow.zoomOut(_:)), "-"),
            entry(L("studio.menu.actualSize"), #selector(EditorWindow.zoomToActualSize(_:)), "0"),
            entry(L("editor.zoom.fit"), #selector(EditorWindow.zoomToFit(_:)), "9"),
            .separator(),
            entry(L("studio.menu.fullScreen"), #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control]),
        ])
        NSApp.windowsMenu = add(L("studio.menu.window"), to: bar, [
            entry(L("studio.menu.minimize"), #selector(NSWindow.performMiniaturize(_:)), "m"),
            entry(L("studio.menu.zoomWindow"), #selector(NSWindow.performZoom(_:))),
            .separator(),
            entry(L("studio.menu.toFront"), #selector(NSApplication.arrangeInFront(_:))),
        ])
        return bar
    }

    @discardableResult
    private static func add(_ title: String, to bar: NSMenu, _ items: [NSMenuItem]) -> NSMenu {
        let menu = NSMenu(title: title)
        for item in items { menu.addItem(item) }
        bar.addItem(submenu(title, menu))
        return menu
    }

    private static func submenu(_ title: String, _ menu: NSMenu) -> NSMenuItem {
        let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        holder.submenu = menu
        return holder
    }

    /// Without a target whatever has the keyboard gets the command. If nobody knows it, AppKit disables the entry.
    private static func entry(
        _ title: String, _ action: Selector, _ key: String = "", _ modifiers: NSEvent.ModifierFlags = .command,
        of target: AnyObject? = nil
    ) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        item.keyEquivalentModifierMask = modifiers
        item.target = target
        return item
    }
}
