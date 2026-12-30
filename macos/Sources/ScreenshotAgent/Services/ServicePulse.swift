import Dispatch
import Synchronization

/// Asks a service again and again whether it is still there, for as long as somebody waits for it. On a very busy Mac the system sometimes leaves
/// a sandboxed process hanging for good: it does nothing any more, and nobody ever hears that it is over.
nonisolated final class ServicePulse: Sendable {
    /// How many questions in a row may remain without an answer.
    private static let patience = 3

    private struct State {
        var open = 1
        var timer: (any DispatchSourceTimer)?
    }

    private let state = Mutex(State())
    private let ask: @Sendable (@escaping @Sendable () -> Void) -> Void

    /// `interval` is in seconds. `ask` calls what it is given as soon as there is an answer, and `onSilence` is called once.
    init(every interval: Double, ask: @escaping @Sendable (@escaping @Sendable () -> Void) -> Void, onSilence: @escaping @Sendable () -> Void) {
        self.ask = ask
        let timer = DispatchSource.makeTimerSource(queue: .global(qos: .userInitiated))
        timer.setEventHandler { [weak self] in
            guard let self else { return }
            let isSilent = state.withLock { state in
                state.open += 1
                return state.open > Self.patience
            }
            guard isSilent else { return question() }
            stop()
            onSilence()
        }
        timer.schedule(deadline: .now() + interval, repeating: interval)
        timer.activate()
        state.withLock { $0.timer = timer }
        question()
    }

    deinit { stop() }

    func stop() {
        state.withLock { state in
            state.timer?.cancel()
            state.timer = nil
        }
    }

    private func question() { ask { [weak self] in self?.state.withLock { $0.open = 0 } } }
}
