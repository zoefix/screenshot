import Carbon.HIToolbox
import Foundation

/// A key with modifiers, stored as `shift+cmd+18`.
public struct HotKey: Hashable, Sendable, PreferenceValue {
    public struct Modifiers: OptionSet, Hashable, Sendable {
        public let rawValue: UInt8
        public init(rawValue: UInt8) { self.rawValue = rawValue }
        public static let control = Modifiers(rawValue: 1)
        public static let option = Modifiers(rawValue: 2)
        public static let shift = Modifiers(rawValue: 4)
        public static let command = Modifiers(rawValue: 8)
    }

    public var keyCode: UInt16
    public var modifiers: Modifiers

    public init(keyCode: UInt16, modifiers: Modifiers) {
        self.keyCode = keyCode
        self.modifiers = modifiers
    }

    private static let names: [(Modifiers, String)] = [(.control, "ctrl"), (.option, "alt"), (.shift, "shift"), (.command, "cmd")]

    public init?(text: String) {
        var parts = text.split(separator: "+").map(String.init)
        guard let last = parts.popLast(), let code = UInt16(last), code < 128 else { return nil }
        var modifiers = Modifiers()
        for part in parts {
            guard let match = Self.names.first(where: { $0.1 == part }) else { return nil }
            modifiers.insert(match.0)
        }
        self.init(keyCode: code, modifiers: modifiers)
    }

    public var text: String {
        (Self.names.filter { modifiers.contains($0.0) }.map(\.1) + [String(keyCode)]).joined(separator: "+")
    }

    public static func read(_ object: Any) -> HotKey? { (object as? String).flatMap(HotKey.init(text:)) }
    public var stored: Any? { text }

    /// Function keys work alone; anything else needs a modifier besides Shift, or it would swallow normal typing.
    public var isUsable: Bool { KeyNames.isFunctionKey(keyCode) || !modifiers.isDisjoint(with: [.control, .option, .command]) }

    /// ⌃⌥⇧⌘ in the system's order, then the key as labelled on the current keyboard.
    public var displayText: String { displayParts.joined() }

    public var displayParts: [String] {
        let symbols: [(Modifiers, String)] = [(.control, "⌃"), (.option, "⌥"), (.shift, "⇧"), (.command, "⌘")]
        return symbols.filter { modifiers.contains($0.0) }.map(\.1) + [KeyNames.name(of: keyCode)]
    }

    public var carbonModifiers: UInt32 {
        var flags = 0
        if modifiers.contains(.control) { flags |= controlKey }
        if modifiers.contains(.option) { flags |= optionKey }
        if modifiers.contains(.shift) { flags |= shiftKey }
        if modifiers.contains(.command) { flags |= cmdKey }
        return UInt32(flags)
    }
}
