import Foundation

/// What Studio wants from the main program, which is the only one that gets to the keys: the keychain lets nobody else
/// read what it has kept. Studio starts it with `argument`, writes the order as JSON to it and closes the pipe, and the
/// answer comes back the same way. A key that is kept never comes back.
public struct KeyOrder: Codable, Sendable, Equatable {
    public static let argument = "--model-key"

    public enum Action: String, Codable, Sendable {
        /// Only says whether there is a key for the address.
        case look
        /// Tries to reach the service, with the key of the order or, when that is empty, with the one that is kept for
        /// this very address.
        case check
        /// Keeps the key of the order for the address, in place of the one before.
        case keep
        case forget
    }

    public var action: Action
    public var access: ModelAccess

    public init(_ action: Action, _ access: ModelAccess) {
        self.action = action
        self.access = access
    }
}

public struct KeyAnswer: Codable, Sendable, Equatable {
    /// There is a key for the address now.
    public var isKept: Bool
    /// Only after `check`.
    public var check: ModelCheck?

    public init(isKept: Bool, check: ModelCheck? = nil) {
        self.isKept = isKept
        self.check = check
    }
}
