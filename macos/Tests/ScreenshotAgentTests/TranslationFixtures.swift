import AppKit
import CoreGraphics
import Export
import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
@testable import ScreenshotAgent

/// Translates the way a test wants it, and remembers what it was asked for.
nonisolated final class FakeTranslator: Translating {
    typealias Tell = @Sendable (TranslationEvent) -> Void

    private let work: @Sendable (_ job: TranslateJob, _ round: Int, _ tell: Tell) async throws -> TranslationOutcome
    private let write: @Sendable (_ job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock])
    private let asked = Mutex<[TranslateJob]>([])

    init(
        letter write: @escaping @Sendable (_ job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock]) = { job in
            let words = job.texts.sorted { $0.key < $1.key }
            return (TranslationSample.atlas(), words.map { TranslationSample.lettered($0.key, $0.value, .system) })
        },
        _ work: @escaping @Sendable (_ job: TranslateJob, _ round: Int, _ tell: Tell) async throws -> TranslationOutcome
    ) {
        self.work = work
        self.write = write
    }

    var jobs: [TranslateJob] { asked.withLock { $0 } }

    func translate(
        _ picture: Bitmap, job: TranslateJob, onEvent: @escaping @Sendable (TranslationEvent) -> Void
    ) async throws -> TranslationOutcome {
        let round = asked.withLock { jobs -> Int in
            jobs.append(job)
            return jobs.count
        }
        return try await work(job, round, onEvent)
    }

    func letter(_ picture: Bitmap, job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock]) { try await write(job) }
}

/// A picture of 200 by 100 pixels with a heading, a paragraph and a number.
nonisolated enum TranslationSample {
    static let size = CGSize(width: 200, height: 100)

    static func content(origin: CGPoint = CGPoint(x: 300, y: 200)) -> ImageContent {
        ImageContent(
            picture: solidPicture(200, 100, 0xFFFF_FFFF), region: PixelRect(x: 0, y: 0, width: 200, height: 100), scale: 2, origin: origin,
            display: 1)
    }

    static func page(_ target: String = "zh-Hant") -> TranslationPage {
        TranslationPage(
            blocks: [
                block(0, .heading, "Hello", CGRect(x: 10, y: 10, width: 60, height: 20)),
                block(1, .paragraph, "The world", CGRect(x: 10, y: 40, width: 100, height: 20)),
                block(2, .paragraph, "42", CGRect(x: 10, y: 70, width: 30, height: 20), isKept: true),
            ],
            source: "en", target: target)
    }

    static func block(_ id: Int, _ kind: TextBlock.Kind, _ text: String, _ area: CGRect, isKept: Bool = false) -> PageBlock {
        PageBlock(id: id, kind: kind, text: text, area: area, lines: [area], language: "en", isKept: isKept)
    }

    /// Green where the words are, and nothing at the right end.
    static func atlas() -> Bitmap {
        let atlas = solidPicture(100, 60, 0)
        atlas.write { bytes, stride in
            for y in 0..<60 {
                let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
                for x in 0..<40 { row[x] = 0xFF00_FF00 }
            }
        }
        return atlas
    }

    static func lettered(_ id: Int, _ text: String, _ origin: LetteredBlock.Origin, isTruncated: Bool = false) -> LetteredBlock {
        let row = CGFloat(id)
        return LetteredBlock(
            id: id, text: text, area: CGRect(x: 10, y: 10 + 30 * row, width: 60, height: 18), place: CGRect(x: 0, y: 20 * row, width: 60, height: 18),
            isTruncated: isTruncated, origin: origin)
    }

    static func words(_ hello: String = "你好", _ world: String = "世界", _ origin: LetteredBlock.Origin = .system) -> TranslationEvent {
        .lettered(atlas(), [lettered(0, hello, origin), lettered(1, world, origin)])
    }
}

/// Uses the model that it is told to, except for an app that is nobody's business.
struct FakePlanner: TranslationPlanning {
    static let secretApp = "com.example.bank"
    var model = TranslationPlan.Model.unwanted
    /// Nil leads to a made-up model.
    var access: (@Sendable () -> ModelAccess)?
    /// What the settings say about the language.
    var target: @Sendable () -> String = { "zh-Hant" }

    func plan(for content: ImageContent, app: String?) -> TranslationPlan {
        var job = TranslateJob(region: CGRect(origin: .zero, size: TranslationSample.size), scale: content.scale, target: target(), second: "en")
        guard app != Self.secretApp else { return TranslationPlan(job: job, model: .excluded) }
        if case .used(.service(let service)) = model { job.model = access?() ?? ModelAccess(service, .chat, endpoint: "https://api.example.com/v1", model: ModelChoice(id: "m"), key: "k") }
        return TranslationPlan(job: job, model: model)
    }
}

/// Waits until something is the case, or until it is clear that it will never be.
func eventually(_ condition: () -> Bool) async -> Bool {
    for _ in 0..<500 where !condition() { try? await Task.sleep(for: .milliseconds(10)) }
    return condition()
}
