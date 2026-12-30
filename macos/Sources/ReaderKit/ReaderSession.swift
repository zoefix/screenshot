import Foundation
import IOSurface
import ScreenshotKit
import Synchronization

/// What one connection asks for. When the connection ends, nobody waits for it anymore.
final class ReaderSession: NSObject, ReaderProtocol, Sendable {
    /// Far more than a job needs.
    private static let longestJob = 1 << 14

    private let queue: RequestQueue
    private let requests = Mutex<[Task<Void, Never>]>([])

    init(queue: RequestQueue) { self.queue = queue }

    func read(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) {
        add(priority: .userInitiated) { [queue] in
            let result: Data
            do {
                let job = try Self.job(from: job)
                let found = try await ImageReader.read(surface, job: job) { queue.lifetime.progress() }
                result = try JSONEncoder().encode(found)
            } catch {
                return reply(nil, ReaderError.reason(for: error))
            }
            reply(result, nil)
        }
    }

    func prepare(step: Int, reply: @escaping @Sendable (Bool) -> Void) {
        // The first one is for somebody who is about to read something.
        add(priority: step == 0 ? .userInitiated : .background) { reply(await ImageReader.prepare(step: step)) }
    }

    func end() {
        for request in requests.withLock({ $0 }) { request.cancel() }
    }

    private func add(priority: TaskPriority, _ work: @escaping @Sendable () async -> Void) {
        let request = queue.add(priority: priority, work)
        requests.withLock { $0.append(request) }
    }

    private static func job(from data: Data) throws -> ReadJob {
        guard data.count <= longestJob, let job = try? JSONDecoder().decode(ReadJob.self, from: data) else {
            throw ReaderError.badInput
        }
        return job
    }
}
