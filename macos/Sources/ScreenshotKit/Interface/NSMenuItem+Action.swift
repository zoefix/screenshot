import AppKit

extension NSMenuItem {
    /// An item that does something by itself, without a target that has to be around.
    @MainActor
    public convenience init(
        _ title: String, symbol: String? = nil, isOn: Bool = false, isEnabled: Bool = true, perform: @escaping @MainActor () -> Void
    ) {
        let action = MenuAction(perform)
        self.init(title: title, action: #selector(MenuAction.run), keyEquivalent: "")
        target = action
        // The target alone would be gone at once.
        representedObject = action
        image = symbol.flatMap { NSImage(systemSymbolName: $0, accessibilityDescription: nil) }
        state = isOn ? .on : .off
        self.isEnabled = isEnabled
    }
}

@MainActor
private final class MenuAction: NSObject {
    private let perform: @MainActor () -> Void

    init(_ perform: @escaping @MainActor () -> Void) { self.perform = perform }

    @objc func run() { perform() }
}
