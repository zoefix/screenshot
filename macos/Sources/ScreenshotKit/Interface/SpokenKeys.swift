/// The names of keys, because VoiceOver reads their symbols in strange ways or not at all. Those with a name printed on them keep it.
public enum SpokenKeys {
    private static let names: [Character: String] = [
        "⌃": "Control", "⌥": "Option", "⇧": "Shift", "⌘": "Command", "↩": "Return", "⌤": "Enter", "⇥": "Tab", "⌫": "Delete",
        "⌦": "Forward Delete", "⎋": "Escape", "↖": "Home", "↘": "End", "⇞": "Page Up", "⇟": "Page Down",
        "␣": L("access.key.space"), "←": L("access.key.left"), "→": L("access.key.right"), "↑": L("access.key.up"),
        "↓": L("access.key.down"),
    ]
    /// The way all four are written next to what they do.
    private static let arrows = "← ↑ ↓ →"

    /// `keys` is what is shown for them, such as `⇧⌘C`, `esc` or `⌘ ← ↑ ↓ →`.
    public static func text(for keys: String) -> String {
        switch keys.lowercased() {
        case "esc": return "Escape"
        case "space": return L("access.key.space")
        default: break
        }
        guard !keys.hasSuffix(arrows) else {
            return [text(for: String(keys.dropLast(arrows.count))), L("access.key.arrows")].filter { !$0.isEmpty }.joined(separator: " ")
        }
        var words: [String] = [], word = ""
        for letter in keys {
            let name = names[letter]
            if name != nil || letter == " " {
                if !word.isEmpty { words.append(word) }
                word = ""
            } else {
                word.append(letter)
            }
            if let name { words.append(name) }
        }
        if !word.isEmpty { words.append(word) }
        return words.joined(separator: " ")
    }
}
