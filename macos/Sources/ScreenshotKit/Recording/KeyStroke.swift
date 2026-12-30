import Foundation

/// Something about the keyboard that a recording shows. It says no more than what will be seen, and only in that moment.
public enum KeyStroke: Codable, Sendable, Equatable {
    /// Keys that were pressed together, as they are labeled: ⇧, ⌘ and P.
    case shortcut([String])
    /// A single key that types nothing one could see, such as Return.
    case key(String)
    case text(String)
    /// The modifiers that are held down until another key follows. Empty when they were released.
    case held([String])
}
