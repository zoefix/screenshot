import Darwin
import Dispatch
import Foundation
import Synchronization

/// Decides when the process ends, because only that gives back the memory that Vision takes: soon after the last
/// request, without the app at once, and also when Vision does not come back.
final class Lifetime: Sendable {
    /// In seconds.
    struct Limits: Sendable {
        /// After the last request or connection.
        var rest = 10.0
        /// Without any progress. The first time, a fast Mac needs 40 seconds to get the models ready, and a slow one
        /// that does it in the background many times as long.
        var work = 600.0
        /// For a request that nobody waits for anymore. Leaves time to get the models ready for the next one.
        var farewell = 60.0
    }

    private struct State: Sendable {
        /// Those that wait for their turn, the one that has it, and those that only wait for somebody else, such as a model.
        var requests = 0
        /// Until when somebody else may be silent, if one of the requests waits for that.
        var patience: DispatchTime?
        /// The number of the appointment to end the process. All before it are off.
        var appointment = 0
    }

    private let limits: Limits
    private let end: @Sendable () -> Void
    private let state = Mutex(State())
    private let app = Mutex<(any DispatchSourceProcess)?>(nil)

    /// The usual end does not wait for the libraries of the system to clean up.
    init(limits: Limits = Limits(), end: @escaping @Sendable () -> Void = { _exit(0) }) {
        self.limits = limits
        self.end = end
    }

    /// Without the app nobody is left who could ask for something.
    func follow(_ process: pid_t) {
        app.withLock { [end] app in
            guard app == nil else { return }
            let source = DispatchSource.makeProcessSource(identifier: process, eventMask: .exit, queue: .global())
            source.setEventHandler { end() }
            source.activate()
            app = source
        }
    }

    /// A connection has come or gone.
    func touch() { appoint { [limits] in $0.requests == 0 ? limits.rest : nil } }

    /// A request has come. Every one of them has to finish.
    func begin() {
        appoint { [limits] state in
            state.requests += 1
            return state.requests == 1 ? limits.work : nil
        }
    }

    /// One of the requests is getting on.
    func progress() { appoint { [limits] _ in limits.work } }

    /// One of the requests waits for somebody else, who may need as many seconds. Whatever the others do does not shorten that.
    func wait(_ seconds: Double) {
        appoint { [limits] state in
            let end = DispatchTime.now() + seconds + limits.farewell
            state.patience = state.patience.map { max($0, end) } ?? end
            return limits.work
        }
    }

    /// Nobody needs one of the requests anymore. It is about to notice. What the others wait for goes on.
    func abandon() {
        appoint { [limits] state in
            if state.requests == 1 { state.patience = nil }
            return limits.farewell
        }
    }

    func finish() {
        appoint { [limits] state in
            state.requests -= 1
            guard state.requests == 0 else { return limits.work }
            state.patience = nil
            return limits.rest
        }
    }

    /// Ends the process after so many seconds, but not before somebody else has had their time, and not if there is a new appointment until
    /// then.
    private func appoint(_ change: (inout State) -> Double?) {
        let appointment = state.withLock { state -> (number: Int, end: DispatchTime)? in
            guard let delay = change(&state) else { return nil }
            state.appointment += 1
            let end = DispatchTime.now() + delay
            return (state.appointment, state.patience.map { max($0, end) } ?? end)
        }
        guard let appointment else { return }
        DispatchQueue.global().asyncAfter(deadline: appointment.end) { [self] in
            // With the lock, so that nobody comes between the decision and the end.
            state.withLock { if $0.appointment == appointment.number { end() } }
        }
    }
}
