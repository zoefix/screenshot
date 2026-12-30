import AppKit
import ScreenshotKit

/// A window of this app that lies above everything else and never asks for the keyboard.
protocol FloatingWindow: NSWindow {
    /// Whether there is something in it to be done.
    var isReachable: Bool { get }
    /// Lets the keyboard in, without activating the app. It goes back by itself when the window closes.
    func takeKeyboard()
}

extension FloatingWindow {
    /// One that is on its way out takes no clicks any more.
    var isReachable: Bool { isVisible && !ignoresMouseEvents }
}

/// The way to all of them without a mouse: thumbnails, pinned images, texts, translations and the controls of a recording.
enum FloatingWindows {
    /// For a menu: that of the menu bar can be opened with a key of the system, and so it leads to all of them.
    static var title: String { L("access.windows") }

    /// The most recent one comes first.
    static var all: [any FloatingWindow] {
        guard let app = NSApp else { return [] }
        return app.windows.compactMap { $0 as? any FloatingWindow }.filter { $0.isReachable }.reversed()
    }

    /// Goes to the next one, or to the one before, and around at the ends. Returns false when there is none.
    @discardableResult
    static func focusNext(_ step: Int = 1) -> Bool {
        let windows = all
        guard !windows.isEmpty else { return false }
        let place = windows.firstIndex { $0.isKeyWindow }
        windows[place.map { ($0 + step + windows.count) % windows.count } ?? 0].takeKeyboard()
        return true
    }
}

extension RecordBar: FloatingWindow {}
extension ThumbnailPanel: FloatingWindow {}
extension TextPanel: FloatingWindow {}
extension PinPanel: FloatingWindow {
    /// Without a mouse this is the only way back from letting clicks through.
    var isReachable: Bool { isVisible && (isClickThrough || !ignoresMouseEvents) }
}
extension TranslationPanel: FloatingWindow {}
