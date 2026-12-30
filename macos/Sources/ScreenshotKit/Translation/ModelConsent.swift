import Foundation

/// The computers and assistants that the user has allowed to get pictures and texts, as `Key.modelConsent` stores them. A
/// changed address is another computer, and needs a new permission.
public struct ModelConsent: Sendable {
    private let preferences: Preferences

    public init(_ preferences: Preferences) { self.preferences = preferences }

    public func includes(_ host: String) -> Bool { hosts.contains(host.lowercased()) }

    public func add(_ host: String) {
        guard !host.isEmpty, !includes(host) else { return }
        preferences[Key.modelConsent] = (hosts + [host.lowercased()]).joined(separator: "\n")
    }

    public func remove(_ host: String) {
        preferences[Key.modelConsent] = hosts.filter { $0 != host.lowercased() }.joined(separator: "\n")
    }

    /// In the order in which the user has agreed.
    public var hosts: [String] { preferences[Key.modelConsent].split(whereSeparator: \.isNewline).map(String.init) }
}
