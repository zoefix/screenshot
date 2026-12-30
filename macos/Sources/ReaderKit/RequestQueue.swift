import Synchronization

/// Works on one request after the other, in the order in which they came. Several at once would take up more memory,
/// and none of them would be done any sooner.
final class RequestQueue: Sendable {
    let lifetime: Lifetime
    private let last = Mutex<Task<Void, Never>?>(nil)

    init(lifetime: Lifetime = Lifetime()) { self.lifetime = lifetime }

    /// The work has to end soon after its task was cancelled.
    func add(priority: TaskPriority, _ work: @escaping @Sendable () async -> Void) -> Task<Void, Never> {
        lifetime.begin()
        return last.withLock { [lifetime] last in
            let previous = last
            let task = Task(priority: priority) {
                await previous?.value
                lifetime.progress()
                await withTaskCancellationHandler { await work() } onCancel: { lifetime.abandon() }
                lifetime.finish()
            }
            last = task
            return task
        }
    }
}
