import Darwin
import Dispatch
import Synchronization

/// Notices when this process has work but does nothing at all. That is how it looks when the system waits inside of a call for something that never
/// comes, and nobody can end such a call.
final class StallWatch: Sendable {
    /// How often it looks, in seconds, and how often in a row nothing may have happened.
    private static let pulse = 10, patience = 3
    /// Less than this is only the time it takes to look, in seconds of a processor.
    private static let least = 0.01

    private struct State {
        var last: Double
        var idle = 0
        /// Not a task: whoever is stuck may hold every thread that tasks have.
        var timer: (any DispatchSourceTimer)?
    }

    private let state: Mutex<State>
    private let clock: @Sendable () -> Double
    private let onStall: @Sendable () -> Void

    /// `clock` tells how many seconds of a processor the process has needed so far. `onStall` is called once.
    init(clock: @escaping @Sendable () -> Double = { Double(Darwin.clock()) / Double(CLOCKS_PER_SEC) }, onStall: @escaping @Sendable () -> Void) {
        self.clock = clock
        self.onStall = onStall
        state = Mutex(State(last: clock()))
    }

    func start() {
        let timer = DispatchSource.makeTimerSource(queue: .global(qos: .utility))
        timer.setEventHandler { [weak self] in self?.look() }
        timer.schedule(deadline: .now() + .seconds(Self.pulse), repeating: .seconds(Self.pulse), leeway: .seconds(1))
        timer.activate()
        state.withLock { $0.timer = timer }
    }

    func stop() {
        state.withLock { state in
            state.timer?.cancel()
            state.timer = nil
        }
    }

    func look() {
        let now = clock()
        let isStalled = state.withLock { state in
            state.idle = now - state.last < Self.least ? state.idle + 1 : 0
            state.last = now
            return state.idle == Self.patience
        }
        guard isStalled else { return }
        stop()
        onStall()
    }
}
