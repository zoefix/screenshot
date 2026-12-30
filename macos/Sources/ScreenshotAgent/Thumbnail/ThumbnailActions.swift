import AppKit
import ScreenshotKit

/// Everything that can be done with a thumbnail, for its menu, for the keyboard and for VoiceOver.
struct ThumbnailActions {
    struct Entry {
        let action: ThumbnailView.Action
        let name: String
        let symbol: String
        /// Works while the thumbnail has the keyboard, with Command or without it.
        let key: String
    }

    /// The groups of the menu.
    let groups: [[Entry]]

    init(_ thumbnail: Thumbnail) {
        // A movie is in the user's folder already.
        let isMovie = thumbnail.movieSeconds != nil
        let first = [
            Entry(action: .copy, name: L("action.copy"), symbol: "doc.on.doc", key: "c"),
            isMovie ? Entry(action: .edit, name: L("thumbnail.trim"), symbol: "scissors", key: "e")
                : Entry(action: .save, name: L("action.save"), symbol: "square.and.arrow.down", key: "s"),
            Entry(action: .share, name: L("thumbnail.share"), symbol: "square.and.arrow.up", key: ""),
        ]
        let capture = thumbnail.capture == nil ? [] : [
            Entry(action: .edit, name: L("thumbnail.edit"), symbol: "pencil.tip", key: "e"),
            Entry(action: .pin, name: L("selection.pin"), symbol: "pin", key: "p"),
            Entry(action: .read, name: L("selection.read"), symbol: "text.viewfinder", key: "o"),
            Entry(action: .translate, name: L("selection.translate"), symbol: "translate", key: "t"),
        ]
        let file = [
            Entry(action: .open, name: L("thumbnail.open"), symbol: "eye", key: " "),
            Entry(action: .reveal, name: L("thumbnail.reveal"), symbol: "folder", key: ""),
        ]
        groups = [first, capture, file, [Entry(action: .close, name: L("action.close"), symbol: "xmark", key: "\u{8}")]].filter { !$0.isEmpty }
    }

    /// What Return and VoiceOver do with it.
    var main: ThumbnailView.Action { groups.joined().contains { $0.action == .edit } ? .edit : .open }

    func action(for event: NSEvent) -> ThumbnailView.Action? {
        guard event.modifierFlags.isDisjoint(with: [.control, .option]) else { return nil }
        switch Int(event.keyCode) {
        case KeyCode.returnKey, KeyCode.enter: return main
        case KeyCode.escape, 51, 117: return .close
        default:
            let key = event.charactersIgnoringModifiers?.lowercased() ?? ""
            if key == "w", event.modifierFlags.contains(.command) { return .close }
            return key.isEmpty ? nil : groups.joined().first { $0.key == key }?.action
        }
    }

    func menu(_ perform: @escaping @MainActor (ThumbnailView.Action) -> Void) -> NSMenu {
        let menu = NSMenu()
        for group in groups {
            if !menu.items.isEmpty { menu.addItem(.separator()) }
            for entry in group {
                let item = NSMenuItem(entry.name, symbol: entry.symbol) { perform(entry.action) }
                item.keyEquivalent = entry.key
                item.keyEquivalentModifierMask = []
                menu.addItem(item)
            }
        }
        return menu
    }
}
