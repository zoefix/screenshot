import Foundation

/// Listens to a distributed notification for as long as it lives. The notification's object is the message.
final class DistributedObservation {
    private var token: (any NSObjectProtocol)?

    init(_ name: Notification.Name, handler: @escaping @MainActor @Sendable (String) -> Void) {
        token = DistributedNotificationCenter.default().addObserver(forName: name, object: nil, queue: .main) { notification in
            guard let message = notification.object as? String else { return }
            MainActor.assumeIsolated { handler(message) }
        }
    }

    deinit {
        if let token { DistributedNotificationCenter.default().removeObserver(token) }
    }
}
