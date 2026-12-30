import AppKit

/// What lies above what while something is recorded. The controls come last, or something could keep people from ending it.
enum RecordLevel {
    static let frame = NSWindow.Level.statusBar
    static let drawing = above(1)
    /// The camera and the keys.
    static let companions = above(2)
    static let controls = above(3)

    private static func above(_ steps: Int) -> NSWindow.Level { NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue + steps) }
}
