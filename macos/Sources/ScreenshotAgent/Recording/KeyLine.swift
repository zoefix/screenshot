import ScreenshotKit

/// What is to be read about the keyboard at one moment: the last shortcut, or what is being typed.
nonisolated struct KeyLine: Equatable {
    enum Part: Equatable {
        case text(String)
        /// Keys next to each other, and how often they were pressed one after the other.
        case keys([String], count: Int)

        /// How much room it takes, a key as much as a character.
        var length: Int {
            switch self {
            case .text(let text): text.count
            case .keys(let keys, _): keys.count
            }
        }
    }

    /// Longer than this is no longer read, only seen.
    static let limit = 24

    private(set) var parts: [Part] = []
    /// A shortcut stands alone. What is typed goes on.
    private var isShortcut = false

    var isEmpty: Bool { parts.isEmpty }

    /// Modifiers that are only held down are not part of it: another key may follow at once.
    mutating func add(_ stroke: KeyStroke) {
        switch stroke {
        case .shortcut(let keys):
            if isShortcut, count(up: keys) { return }
            parts = [.keys(keys, count: 1)]
            isShortcut = true
        case .key(let key):
            beginTyping()
            if !count(up: [key]) { parts.append(.keys([key], count: 1)) }
        case .text(let text):
            beginTyping()
            if case .text(let before) = parts.last { parts[parts.count - 1] = .text(before + text) } else { parts.append(.text(text)) }
        case .held: break
        }
        shorten()
    }

    mutating func clear() { self = KeyLine() }

    private mutating func beginTyping() { if isShortcut { clear() } }

    /// The same keys again are counted instead of shown twice.
    private mutating func count(up keys: [String]) -> Bool {
        guard case .keys(keys, count: let count) = parts.last else { return false }
        parts[parts.count - 1] = .keys(keys, count: count + 1)
        return true
    }

    /// The oldest goes first.
    private mutating func shorten() {
        while parts.count > 1 || !isShortcut, parts.map(\.length).reduce(0, +) > Self.limit, let first = parts.first {
            if case .text(let text) = first, text.count > 1 { parts[0] = .text(String(text.dropFirst())) } else { parts.removeFirst() }
        }
    }
}
