import Foundation

/// The apps whose windows are never kept, as `Key.historyExcludedApps` stores them: a bundle identifier on each line.
public struct ExcludedApps: Sendable, Equatable {
    /// In the order they were added.
    public private(set) var identifiers: [String] = []

    public init(_ text: String) {
        for line in text.split(whereSeparator: \.isNewline) { add(String(line)) }
    }

    public var text: String { identifiers.joined(separator: "\n") }

    /// Like the system, this makes no difference between capital and small letters.
    public func contains(_ identifier: String?) -> Bool {
        guard let identifier else { return false }
        return identifiers.contains { $0.caseInsensitiveCompare(identifier) == .orderedSame }
    }

    /// The same, and also for what belongs to one of these apps: its part in the menu bar has the same identifier with a dot and more
    /// behind it.
    public func covers(_ identifier: String?) -> Bool {
        guard let identifier = identifier?.lowercased() else { return false }
        return identifiers.contains { app in
            let app = app.lowercased()
            return identifier == app || identifier.hasPrefix(app + ".")
        }
    }

    /// Leaves out what is there already, and what is no identifier.
    public mutating func add(_ identifier: String) {
        let identifier = identifier.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !identifier.isEmpty, !identifier.contains(where: \.isNewline), !contains(identifier) else { return }
        identifiers.append(identifier)
    }

    public mutating func remove(_ identifier: String) {
        identifiers.removeAll { $0.caseInsensitiveCompare(identifier) == .orderedSame }
    }
}
