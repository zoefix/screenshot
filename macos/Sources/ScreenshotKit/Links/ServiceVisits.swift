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
    private let state = Mutex(State())

    /// `rest` is in seconds. The usual end does not wait for the libraries of the system to clean up.
    public init(rest: Double, end: @escaping @Sendable () -> Void = { _exit(0) }) {
        self.rest = rest
        self.end = end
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
        DispatchQueue.global().asyncAfter(deadline: .now() + rest) { [self] in
            // With the lock, so that nobody arrives between the decision and the end.
            state.withLock { if $0.present == 0, $0.arrivals == arrivals { end() } }
        }
    }
}
