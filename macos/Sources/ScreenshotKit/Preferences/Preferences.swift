import Foundation

public struct PreferenceKey<Value: PreferenceValue>: Sendable {
    public let name: String
    public let defaultValue: Value

    public init(_ name: String, _ defaultValue: Value) {
        self.name = name
        self.defaultValue = defaultValue
    }
}

/// The app's preferences, shared by all of its processes. A change made by one process reaches the observers of all.
public final class Preferences: @unchecked Sendable {
    public static let shared = Preferences(suite: AppIdentity.bundleID)

    private let defaults: UserDefaults
    private let notification: Notification.Name

    /// Tests pass a suite of their own.
    public init(suite: String) {
        // A process cannot open its own domain as a suite; there it is the standard domain.
        defaults = Bundle.main.bundleIdentifier == suite ? .standard : UserDefaults(suiteName: suite) ?? .standard
        notification = Notification.Name(suite + ".preferences")
    }

    public subscript<Value>(key: PreferenceKey<Value>) -> Value {
        get { defaults.object(forKey: key.name).flatMap(Value.read) ?? key.defaultValue }
        set {
            guard newValue != self[key] || defaults.object(forKey: key.name) == nil else { return }
            if let stored = newValue.stored {
                defaults.set(stored, forKey: key.name)
            } else {
                defaults.removeObject(forKey: key.name)
            }
            announce(key.name)
        }
    }

    public func reset<Value>(_ key: PreferenceKey<Value>) {
        defaults.removeObject(forKey: key.name)
        announce(key.name)
    }

    /// Calls `handler` on the main actor with the name of every key that changes, in any process, until the returned
    /// token goes away.
    public func observe(_ handler: @escaping @MainActor @Sendable (_ name: String) -> Void) -> AnyObject {
        DistributedObservation(notification) { name in handler(name) }
    }

    private func announce(_ name: String) {
        DistributedNotificationCenter.default().postNotificationName(notification, object: name, userInfo: nil, deliverImmediately: true)
    }
}
