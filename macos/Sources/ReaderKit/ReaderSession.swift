import CoreGraphics
import Foundation
import IOSurface
import ScreenshotKit
import Synchronization

/// What one connection asks for. When the connection ends, nobody waits for it anymore.
final class ReaderSession: NSObject, ReaderProtocol, Sendable {
    /// Far more than a job needs, in bytes. With a page that was read before it is larger.
    private static let longestJob = 1 << 14, longestPage = 8 << 20

    private let queue: RequestQueue
    /// Gets to know what happens during a translation. Proxies may be called from any thread.
    private nonisolated(unsafe) let observer: (any TranslateObserver)?
    private let requests = Mutex<[Task<Void, Never>]>([])

    init(queue: RequestQueue, observer: (any TranslateObserver)? = nil) {
        self.queue = queue
        self.observer = observer
    }

    func read(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) {
        add(priority: .userInitiated) { [queue] _ in
            let result: Data
            do {
                let job = try Self.decoded(ReadJob.self, from: job, atMost: Self.longestJob)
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
        add(priority: step == 0 ? .userInitiated : .background) { _ in reply(await ImageReader.prepare(step: step)) }
    }

    func translate(
        _ surface: IOSurface, job: Data, questions: FileHandle?, answers: FileHandle?, reply: @escaping @Sendable (Data?, String?) -> Void
    ) {
        let line = questions.flatMap { questions in
            answers.map { AssistantLine(questions: questions, answers: $0) { [queue] in queue.lifetime.wait($0) } }
        }
        add(priority: .userInitiated) { [self] turn in
            defer { line?.hangUp() }
            let result: Data
            do {
                let job = try Self.decoded(TranslateJob.self, from: job, atMost: Self.longestPage)
                var outcome = try await PictureTranslator().translate(
                    Self.picture(surface), job: job, assistant: job.assistant == nil ? nil : line, onEvent: { [self] in tell($0) },
                    onProgress: { [queue] in queue.lifetime.progress() }, onWait: { [queue] in queue.lifetime.wait($0) }, onWaiting: { turn.end() })
                // The program that asks it did not start.
                if job.assistant != nil, line == nil { outcome.modelProblem = .other(status: 0) }
                result = try JSONEncoder().encode(outcome)
            } catch {
                return reply(nil, ReaderError.reason(for: error))
            }
            reply(result, nil)
        }
    }

    func letter(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (IOSurface?, Data?, String?) -> Void) {
        add(priority: .userInitiated) { _ in
            do {
                let job = try Self.decoded(LetterJob.self, from: job, atMost: Self.longestPage)
                let (atlas, blocks) = try await PictureTranslator().letter(Self.picture(surface), job: job)
                reply(atlas.surface, try JSONEncoder().encode(blocks), nil)
            } catch {
                reply(nil, nil, ReaderError.reason(for: error))
            }
        }
    }

    func check(_ access: Data, reply: @escaping @Sendable (Data?) -> Void) {
        let request = queue.addAside(priority: .userInitiated) { [queue] in
            guard let access = try? Self.decoded(ModelAccess.self, from: access, atMost: Self.longestJob) else { return reply(nil) }
            reply(try? JSONEncoder().encode(await ModelCheck.of(access) { queue.lifetime.wait($0) }))
        }
        requests.withLock { $0.append(request) }
    }

    func end() {
        for request in requests.withLock({ $0 }) { request.cancel() }
    }

    private func add(priority: TaskPriority, _ work: @escaping @Sendable (RequestQueue.Turn) async -> Void) {
        let request = queue.add(priority: priority, work)
        requests.withLock { $0.append(request) }
    }

    /// Every event is a sign of life as well: a model may take long for a large page.
    private func tell(_ event: TranslationEvent) {
        queue.lifetime.progress()
        switch event {
        case .page(let page):
            if let page = try? JSONEncoder().encode(page) { observer?.found(page: page) }
        case .lettered(let atlas, let blocks):
            if let blocks = try? JSONEncoder().encode(blocks) { observer?.lettered(atlas.surface, blocks: blocks) }
        case .refining:
            observer?.refining()
        }
    }

    /// The colors are those that the app has written down on the surface, and otherwise the usual ones.
    private static func picture(_ surface: IOSurface) throws -> Bitmap {
        let profile = IOSurfaceCopyValue(unsafeBitCast(surface, to: IOSurfaceRef.self), kIOSurfaceColorSpace)
        guard let space = profile.flatMap({ CGColorSpace(propertyListPlist: $0) }) ?? CGColorSpace(name: CGColorSpace.sRGB) else {
            throw ReaderError.failed
        }
        return Bitmap(surface: surface, colorSpace: space)
    }

    /// The error of the decoder would quote the job.
    private static func decoded<Job: Decodable>(_ type: Job.Type, from data: Data, atMost length: Int) throws -> Job {
        guard data.count <= length, let job = try? JSONDecoder().decode(type, from: data) else { throw ReaderError.badInput }
        return job
    }
}
