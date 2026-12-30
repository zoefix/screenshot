import Foundation

/// Tells for as long as it lives that a new day has begun.
public final class DayObservation {
    private let token: any NSObjectProtocol

    public init(_ handler: @escaping @MainActor @Sendable () -> Void) {
        token = NotificationCenter.default.addObserver(forName: .NSCalendarDayChanged, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { handler() }
        }
    }

    deinit { NotificationCenter.default.removeObserver(token) }
}
