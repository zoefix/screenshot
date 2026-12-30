import Darwin
import Foundation
import Synchronization

/// Ends the process of a service some time after its last connection is gone, because only that gives back all of its memory.
public final class ServiceVisits: Sendable {
    private struct State: Sendable {
        var present = 0
        /// All there have ever been.
        var arrivals = 0
    }

    private let rest: Double
    private let end: @Sendable () -> Void
    private let later: @Sendable (Double, @escaping @Sendable () -> Void) -> Void
    private let state = Mutex(State())

    /// `rest` is in seconds. The usual end does not wait for the libraries of the system to clean up. Tests have a clock of their own.
    public init(
        rest: Double, end: @escaping @Sendable () -> Void = { _exit(0) },
        later: @escaping @Sendable (Double, @escaping @Sendable () -> Void) -> Void = { DispatchQueue.global().asyncAfter(deadline: .now() + $0, execute: $1) }
    ) {
        self.rest = rest
        self.end = end
        self.later = later
    }

    public func arrive() {
        state.withLock { state in
            state.present += 1
            state.arrivals += 1
        }
    }

    public func leave() {
        let arrivals = state.withLock { state in
            state.present -= 1
            return state.arrivals
        }
        later(rest) { [self] in
            // With the lock, so that nobody arrives between the decision and the end.
            state.withLock { if $0.present == 0, $0.arrivals == arrivals { end() } }
        }
    }
}
