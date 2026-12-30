import AppKit
import ScreenshotKit

/// The grid. Selecting is up to the system; the keys and the commands of the history are not.
final class HistoryCollectionView: NSCollectionView {
    var model: HistoryModel?
    /// Told whether the grid has the keyboard, in the window that is in front.
    var onFocus: ((Bool) -> Void)?
    /// The user has selected everything or nothing.
    var onSelect: (() -> Void)?
    /// The window is on another display, whose points have more or fewer pixels.
    var onScale: (() -> Void)?
    /// Gets the menu for the capture at this place.
    var menuAt: ((IndexPath) -> NSMenu?)?

    private var hasFocus = false

    // MARK: Keyboard

    override func keyDown(with event: NSEvent) {
        let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
        let isPlain = modifiers.isEmpty
        switch event.keyCode {
        case 49 where isPlain: act(.preview, event)
        case 36 where isPlain, 76 where isPlain: act(.edit, event)
        case 31 where isPlain: act(.read, event)
        case 17 where isPlain: act(.translate, event)
        case 51 where isPlain || modifiers == .command, 117 where isPlain: act(.delete, event)
        case 53 where isPlain: model?.select([])
        case 123...126 where selectionIndexPaths.isEmpty: selectFirst()
        default: super.keyDown(with: event)
        }
    }

    /// A key that is held down must not do it again and again.
    private func act(_ action: HistoryAction, _ event: NSEvent) {
        if !event.isARepeat { model?.perform(action) }
    }

    /// The first one that can be seen, for the arrow keys to begin with.
    func selectFirst() {
        let visible = indexPathsForVisibleItems().filter { path in
            guard let frame = layoutAttributesForItem(at: path)?.frame else { return false }
            return visibleRect.contains(CGPoint(x: frame.midX, y: frame.midY))
        }
        guard let first = visible.min(), let entry = (item(at: first) as? HistoryItem)?.entry else { return }
        model?.select([entry.id])
    }

    // MARK: Focus

    override func becomeFirstResponder() -> Bool {
        guard super.becomeFirstResponder() else { return false }
        focusChanged(to: true)
        return true
    }

    override func resignFirstResponder() -> Bool {
        guard super.resignFirstResponder() else { return false }
        focusChanged(to: false)
        return true
    }

    override func viewWillMove(toWindow new: NSWindow?) {
        super.viewWillMove(toWindow: new)
        let center = NotificationCenter.default
        for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification] {
            if let window { center.removeObserver(self, name: name, object: window) }
            if let new { center.addObserver(self, selector: #selector(windowChanged), name: name, object: new) }
        }
    }

    /// The arrow keys work as soon as the window is there.
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        window?.makeFirstResponder(self)
    }

    @objc private func windowChanged(_ notification: Notification) { focusChanged(to: hasFocus) }

    private func focusChanged(to isFocused: Bool) {
        hasFocus = isFocused
        onFocus?(isFocused && window?.isKeyWindow == true)
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        onScale?()
    }

    // MARK: Commands

    override func selectAll(_ sender: Any?) {
        super.selectAll(sender)
        onSelect?()
    }

    override func deselectAll(_ sender: Any?) {
        super.deselectAll(sender)
        onSelect?()
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        indexPathForItem(at: convert(event.locationInWindow, from: nil)).flatMap { menuAt?($0) }
    }

    /// From the keyboard it is about what is selected, wherever the pointer is.
    override func showContextMenuForSelection(_ sender: Any?) {
        guard let path = selectionIndexPaths.min(), let frame = layoutAttributesForItem(at: path)?.frame, let menu = menuAt?(path)
        else { return NSSound.beep() }
        scrollToVisible(frame)
        menu.popUp(positioning: nil, at: CGPoint(x: frame.midX, y: frame.midY), in: self)
    }

    @objc func copy(_ sender: Any?) { model?.perform(.copy) }
    @objc func delete(_ sender: Any?) { model?.perform(.delete) }
}

extension HistoryCollectionView: NSMenuItemValidation {
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(copy(_:)): model?.canPerform(.copy) == true
        case #selector(delete(_:)): model?.canPerform(.delete) == true
        default: true
        }
    }
}
