import CoreMedia
import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import RecorderKit

@Suite(.serialized, .timeLimit(.minutes(2))) struct RecordingTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    private func job(sound: Bool = false, microphone: String? = nil) throws -> RecordJob {
        RecordJob(source: .display(1), width: 320, height: 200, framesPerSecond: 30, capturesSystemSound: sound, microphone: microphone, folder: try folder.bookmark())
    }

    @Test func recordsPicturesAndBothSounds() async throws {
        let progress = Mutex<[RecordProgress]>([])
        let recording = try Recording(
            job(sound: true, microphone: ""), in: folder.url, source: FakeScreen(), report: { step in progress.withLock { $0.append(step) } }, ended: { _, _ in })
        let start = ContinuousClock.now
        try await recording.start()
        try await Task.sleep(for: .seconds(1.6))
        let outcome = try await recording.stop(), result = outcome.result, most = seconds(since: start)
        #expect(outcome.poster?.width == 320 && outcome.poster?.height == 200)
        #expect((1.2...most + 0.1).contains(result.seconds) && result.sounds == [.system, .microphone] && result.bytes > 1000)
        let movie = try await MovieContents(folder.url.appending(path: result.file))
        #expect(abs(movie.seconds - result.seconds) < 0.1 && movie.sounds == 2 && !movie.hasFragments)
        #expect(movie.pictures > (Machine.isVirtual ? 5 : 20))
        let steps = progress.withLock { $0 }, last = try #require(steps.last)
        #expect(steps.count > 5 && last.seconds > 1)
        // Half of the loudest there is, and a tenth.
        #expect(steps.contains { ($0.systemLevel ?? 0) > 0.8 } && steps.contains { (0.5...0.7).contains($0.microphoneLevel ?? 0) })
    }

    @Test func whatHappensDuringAPauseIsLeftOut() async throws {
        let recording = try Recording(job(sound: true), in: folder.url, source: FakeScreen(), report: { _ in }, ended: { _, _ in })
        let start = ContinuousClock.now
        try await recording.start()
        try await Task.sleep(for: .seconds(0.6))
        await recording.setPaused(true)
        let before = seconds(since: start)
        try await Task.sleep(for: .seconds(1))
        let end = ContinuousClock.now
        await recording.setPaused(false)
        try await Task.sleep(for: .seconds(0.6))
        let result = try await recording.stop().result, most = before + seconds(since: end)
        let movie = try await MovieContents(folder.url.appending(path: result.file))
        #expect((0.85...most + 0.1).contains(result.seconds) && abs(movie.seconds - result.seconds) < 0.1)
    }

    /// Someone talks for a while about something that does not move.
    @Test func aStillScreenDoesNotHoldUpTheSound() async throws {
        let recording = try Recording(job(sound: true), in: folder.url, source: FakeScreen(moves: 0...0), report: { _ in }, ended: { _, _ in })
        try await recording.start()
        try await Task.sleep(for: .seconds(3.5))
        // As if the process ended here: only what is on the disk counts. A virtual machine needs longer until there is so much.
        var saved: MovieContents?
        for attempt in 0..<20 where (saved?.seconds ?? 0) <= 1.4 {
            if attempt > 0 { try await Task.sleep(for: .milliseconds(500)) }
            let copy = folder.url.appending(path: "copy-\(attempt).mp4")
            try FileManager.default.copyItem(at: folder.url.appending(path: "recording.mp4"), to: copy)
            saved = try? await MovieContents(copy)
        }
        let copied = try #require(saved)
        #expect(copied.hasFragments && copied.seconds > 1.4 && copied.sounds == 1)
        let result = try await recording.stop().result, movie = try await MovieContents(folder.url.appending(path: result.file))
        #expect(abs(movie.seconds - result.seconds) < 0.1 && movie.pictures >= 3 && Double(movie.pictures) < 3 * movie.seconds)
    }

    @Test func itCanEndByItself() async throws {
        let screen = FakeScreen(), (endings, continuation) = AsyncStream.makeStream(of: (RecordEnding, RecordOutcome?).self)
        let recording = try Recording(job(), in: folder.url, source: screen, report: { _ in }, ended: { continuation.yield(($0, $1)) })
        try await recording.start()
        try await Task.sleep(for: .seconds(0.5))
        screen.end(.sourceGone)
        let (ending, result) = try #require(await endings.first { _ in true })
        #expect(ending == .sourceGone && result != nil)
        await #expect(throws: RecordError.empty) { try await recording.stop() }
    }

    @Test func discardingLeavesNothing() async throws {
        let recording = try Recording(job(), in: folder.url, source: FakeScreen(), report: { _ in }, ended: { _, _ in })
        try await recording.start()
        try await Task.sleep(for: .seconds(0.4))
        await recording.discard()
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.url.path) == [])
    }

    @Test func refusesNonsense() throws {
        var wrong = [try job(), try job(), try job(), try job()]
        wrong[0].width = 321
        wrong[1].height = 0
        wrong[2].framesPerSecond = 0
        wrong[3].area = CGRect(x: 0, y: 0, width: CGFloat.nan, height: 10)
        for job in wrong {
            #expect(throws: RecordError.badInput) {
                try Recording(job, in: folder.url, source: FakeScreen(), report: { _ in }, ended: { _, _ in })
            }
        }
    }
}

private extension Recording {
    /// Without anybody taking time for a choice in between.
    func start() async throws {
        try await prepare()
        try await begin()
    }
}
