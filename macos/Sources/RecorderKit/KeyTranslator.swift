import Carbon.HIToolbox
import Foundation
import ScreenshotKit

/// A key as it was pressed. Lives only until it is clear what of it is shown.
struct KeyPress: Sendable {
    var code: UInt16
    var modifiers: HotKey.Modifiers
    /// What it types.
    var characters: String
}

/// Decides what is shown of a key, and with that what ever leaves the service.
struct KeyTranslator: Sendable {
    let shown: ShownKeys

    /// Keys that type nothing one could see.
    private static let silent: Set<Int> = [
        kVK_Return, kVK_ANSI_KeypadEnter, kVK_Tab, kVK_Delete, kVK_ForwardDelete, kVK_LeftArrow, kVK_RightArrow, kVK_UpArrow, kVK_DownArrow,
        kVK_Home, kVK_End, kVK_PageUp, kVK_PageDown, kVK_Help,
    ]

    /// Nil when nothing of it is to be seen.
    func stroke(for press: KeyPress) -> KeyStroke? {
        guard shown != .off else { return nil }
        let code = Int(press.code), key = HotKey(keyCode: press.code, modifiers: press.modifiers)
        let isSilent = Self.silent.contains(code), isEscape = code == kVK_Escape
        // Function keys are the only ones that work as a shortcut without modifiers. With ⌥ alone many keyboards type @ or [.
        let isFunctionKey = HotKey(keyCode: press.code, modifiers: []).isUsable
        let isShortcut = isFunctionKey || !press.modifiers.isDisjoint(with: [.command, .control])
            || (press.modifiers.contains(.option) && (isSilent || isEscape))
        if isShortcut { return .shortcut(Self.caps(of: key)) }
        if isEscape { return .key(Self.caps(of: key).last ?? "esc") }
        guard shown == .all else { return nil }
        if isSilent {
            let caps = Self.caps(of: key)
            return caps.count == 1 ? .key(caps[0]) : .shortcut(caps)
        }
        var text = press.characters
        text.unicodeScalars.removeAll { Self.isInvisible($0) }
        return text.isEmpty ? nil : .text(text)
    }

    /// The modifiers alone, once one of them is held down that usually has another key follow.
    func held(_ modifiers: HotKey.Modifiers) -> KeyStroke {
        guard shown != .off, !modifiers.isDisjoint(with: [.command, .control, .option]) else { return .held([]) }
        return .held(Array(Self.caps(of: HotKey(keyCode: 0, modifiers: modifiers)).dropLast()))
    }

    /// In the order of the system. The menus have a sign for Escape that is on no keyboard.
    private static func caps(of key: HotKey) -> [String] {
        let caps = key.displayParts
        return Int(key.keyCode) == kVK_Escape ? Array(caps.dropLast()) + ["esc"] : caps
    }

    /// Control characters, and those that stand for function keys.
    private static func isInvisible(_ character: Unicode.Scalar) -> Bool {
        character.properties.generalCategory == .control || (0xF700...0xF8FF).contains(character.value)
    }
}
