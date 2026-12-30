import Synchronization

/// Works on one request after the other, in the order in which they came. Several at once would take up more memory,
/// and none of them would be done any sooner.
final class RequestQueue: Sendable {
    /// The right to work on a picture, which only one request has at a time.
    final class Turn: Sendable {
        private enum State {
            case taken(waiting: [CheckedContinuation<Void, Never>])
            case over
        }

        private let state = Mutex(State.taken(waiting: []))

        fileprivate init() {}

        fileprivate var isOver: Bool {
            state.withLock { state in
                if case .over = state { true } else { false }
            }
        }

        /// The next one may begin, because there is nothing left to do but to wait for somebody else, such as a model.
        func end() {
            let waiting = state.withLock { state -> [CheckedContinuation<Void, Never>] in
                guard case .taken(let waiting) = state else { return [] }
                state = .over
                return waiting
            }
            for next in waiting { next.resume() }
        }

        /// Returns when it is over, even if nobody needs the one who waits anymore. Otherwise two would work at once.
        fileprivate func wait() async {
            await withCheckedContinuation { (next: CheckedContinuation<Void, Never>) in
                let isOver = state.withLock { state -> Bool in
                    guard case .taken(let waiting) = state else { return true }
                    state = .taken(waiting: waiting + [next])
                    return false
                }
                if isOver { next.resume() }
            }
        }
    }

    private struct Place: Sendable {
        let turn: Turn
        let request: Task<Void, Never>
    }

    let lifetime: Lifetime
    /// All that are waiting or at work, in their order.
    private let places = Mutex<[Place]>([])

    init(lifetime: Lifetime = Lifetime()) { self.lifetime = lifetime }

    /// The work has to end soon after its task was cancelled. Its turn ends with it, or earlier if it says so.
    func add(priority: TaskPriority, _ work: @escaping @Sendable (Turn) async -> Void) -> Task<Void, Never> {
        lifetime.begin()
        return places.withLock { [lifetime] places in
            places.removeAll { $0.turn.isOver }
            // Nobody has to wait longer because what is in front of them is less urgent.
            for place in places { place.request.escalatePriority(to: priority) }
            let previous = places.last?.turn, turn = Turn()
            let request = Task(priority: priority) {
                await previous?.wait()
                await Self.run(lifetime) { await work(turn) }
                turn.end()
            }
            places.append(Place(turn: turn, request: request))
            return request
        }
    }

    /// Goes on beside all others and does not wait for them. For what takes hardly any memory, such as waiting for an answer.
    func addAside(priority: TaskPriority, _ work: @escaping @Sendable () async -> Void) -> Task<Void, Never> {
        lifetime.begin()
        return Task(priority: priority) { [lifetime] in await Self.run(lifetime, work) }
    }

    private static func run(_ lifetime: Lifetime, _ work: @Sendable () async -> Void) async {
        lifetime.progress()
        await withTaskCancellationHandler { await work() } onCancel: { lifetime.abandon() }
        lifetime.finish()
    }
}
