import CoreMedia
import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import RecorderKit

private func seconds(_ seconds: Double) -> CMTime { CMTime(seconds: seconds, preferredTimescale: 600) }

/// Pictures that get brighter by ten steps every second, faster than they would come from a screen.
@Suite(.timeLimit(.minutes(2))) struct ReplayTakeTests {
    private let folder: TemporaryFolder
    private let start = CMClock.hostTimeClock.time

    init() throws { folder = try TemporaryFolder() }

    private func take(sounds: Bool = false) throws -> ReplayTake {
        let job = RecordJob(source: .display(1), width: 320, height: 200, framesPerSecond: 30, capturesSystemSound: sounds, folder: Data())
        return try ReplayTake(job, in: folder.url)
    }

    /// Waits for the encoder, which is slower than this on a virtual machine and would leave pictures out.
    private func show(_ times: [Double], in take: ReplayTake) async throws {
        for time in times {
            let picture = try picture(width: 320, height: 200, brightness: UInt8(40 + time * 10))
            var isShown = false
            while !isShown, !take.hasFailed {
                isShown = take.show(picture, at: start + seconds(time))
                try await Task.sleep(for: .milliseconds(5))
            }
        }
    }

    private func wait(for take: ReplayTake, until time: Double) async throws {
        for _ in 0..<1_000 where !take.isComplete(until: start + seconds(time)) { try await Task.sleep(for: .milliseconds(10)) }
        #expect(take.isComplete(until: start + seconds(time)))
    }

    @Test func anExcerptShowsWhatWasThereAtThatTime() async throws {
        let take = try take(), file = folder.url.appending(path: "movie.mp4")
        try await show((0...100).map { Double($0) / 10 }, in: take)
        try await wait(for: take, until: 9)
        let excerpt = try #require(try take.excerpt(from: start + seconds(4.5), to: start + seconds(8), in: folder.url))
        let length = excerpt.range.duration.seconds
        #expect((3.5...4.6).contains(length))
        // What is being saved must not be lost when it gets too old meanwhile.
        take.forget(before: start + seconds(7))
        #expect(try await excerpt.write(to: file).isEmpty)
        excerpt.remove()
        take.close()
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.url.path) == ["movie.mp4"])

        let movie = try await MovieContents(file), shown = try await brightness(of: file)
        #expect(abs(movie.seconds - length) < 0.15 && movie.firstPicture < 0.05)
        for (time, value) in shown {
            let moment = 8 - length + time, expected = 40 + moment * 10
            #expect(abs(Double(value) - expected) < 4, "at \(time)")
        }
        #expect(shown.count > 30)
    }

    /// One picture for five seconds, and only its end is wanted.
    @Test func aStillScreenIsCutInTheMiddle() async throws {
        let take = try take(), file = folder.url.appending(path: "movie.mp4")
        try await show([0, 5, 5.5, 6, 6.5, 7, 7.5], in: take)
        try await wait(for: take, until: 5)
        let excerpt = try #require(try take.excerpt(from: start + seconds(3), to: start + seconds(4.8), in: folder.url))
        #expect(abs(excerpt.range.duration.seconds - 1.8) < 0.01)
        _ = try await excerpt.write(to: file)
        let movie = try await MovieContents(file)
        #expect(abs(movie.seconds - 1.8) < 0.15)
        take.close()
    }

    /// Also when nothing has come for a while. It is loud from the fifth second on for a fifth of a second.
    @Test(arguments: [false, true]) func soundsKeepInStepWithThePictures(hasGap: Bool) async throws {
        let take = try take(sounds: true), file = folder.url.appending(path: "movie.mp4")
        for step in 0..<400 {
            let time = Double(step) / 50
            if step.isMultiple(of: 5) { try await show([time], in: take) }
            if !hasGap || !(170..<230).contains(step) {
                let loudness: Float = (250..<260).contains(step) ? 0.5 : 0.01
                take.hear(try tone(at: start + CMTime(value: Int64(step), timescale: 50), loudness: loudness), of: .system)
            }
            try await Task.sleep(for: .milliseconds(3))
        }
        try await wait(for: take, until: 6)
        let excerpt = try #require(try take.excerpt(from: start + seconds(3), to: start + seconds(6), in: folder.url))
        #expect(try await excerpt.write(to: file) == [.system])
        let movie = try await MovieContents(file), loud = try await loudParts(of: file)
        #expect(movie.sounds == 1 && abs(movie.seconds - excerpt.range.duration.seconds) < 0.15)
        let moment = 5 + SegmentWriter.beginning.seconds - excerpt.range.start.seconds, part = try #require(loud.first)
        #expect(loud.count == 1 && abs(part.lowerBound - moment) < 0.08, "\(loud), not \(moment)")
        take.close()
    }

    @Test func whatIsTooOldLeavesTheDisk() async throws {
        let take = try take()
        try await show((0...80).map { Double($0) / 10 }, in: take)
        try await wait(for: take, until: 7)
        let before = try files()
        take.forget(before: start + seconds(5))
        #expect(try files() < before - 3 && take.isComplete(until: start + seconds(7)))
        #expect(try take.excerpt(from: start + seconds(1), to: start + seconds(3), in: folder.url) == nil)
        take.close()
        #expect(try files() == 0)
    }

    @Test func thereIsNothingBeforeTheFirstPicture() throws {
        let take = try take()
        #expect(take.start == nil && !take.isComplete(until: start) && !take.hasFailed)
        #expect(try take.excerpt(from: start, to: start + seconds(1), in: folder.url) == nil)
        take.close()
    }

    private func files() throws -> Int {
        try FileManager.default.subpathsOfDirectory(atPath: folder.url.path).filter { path in
            var isFolder: ObjCBool = false
            return FileManager.default.fileExists(atPath: folder.url.appending(path: path).path, isDirectory: &isFolder) && !isFolder.boolValue
        }.count
    }
}

@Suite(.serialized, .timeLimit(.minutes(2))) struct ReplayTests {
    private let folder: TemporaryFolder
    private var root: URL { folder.url.appending(path: "replay", directoryHint: .isDirectory) }

    init() throws { folder = try TemporaryFolder() }

    private func job(_ length: Int = 2) -> ReplayJob {
        let recording = RecordJob(source: .display(1), width: 320, height: 200, framesPerSecond: 30, capturesSystemSound: true, folder: Data())
        return ReplayJob(recording: recording, seconds: length)
    }

    @Test func itCanBeSavedAgainAndAgain() async throws {
        let replay = try Replay(job(), in: root, source: FakeScreen(), ended: { _ in })
        try await replay.start()
        try await Task.sleep(for: .seconds(4.5))
        for name in ["first.mp4", "second.mp4"] {
            let file = folder.url.appending(path: name), asked = ContinuousClock.now
            let outcome = try await replay.save(to: file), movie = try await MovieContents(file)
            #expect(ContinuousClock.now - asked < .seconds(4) || Machine.isVirtual, "\(name)")
            #expect(outcome.result.file == name && outcome.result.sounds == [.system] && outcome.result.bytes > 1000 && outcome.poster != nil)
            #expect((1.9...3.2).contains(outcome.result.seconds) && abs(movie.seconds - outcome.result.seconds) < 0.2 && movie.sounds == 1)
            // Fifty steps a second, as `FakeScreen` has them.
            let shown = try await brightness(of: file), first = try #require(shown.first), last = try #require(shown.last)
            let way = Int(((last.seconds - first.seconds) * 50).rounded()), difference = (last.value - first.value - way) % 150
            #expect(min(abs(difference), 150 - abs(difference)) < 8, "\(name)")
        }
        await replay.end()
        #expect(try FileManager.default.contentsOfDirectory(atPath: root.path).isEmpty)
        await #expect(throws: RecordError.empty) { _ = try await replay.save(to: folder.url.appending(path: "third.mp4")) }
    }

    @Test func aStillScreenCanBeSaved() async throws {
        let replay = try Replay(job(), in: root, source: FakeScreen(moves: 0...0), ended: { _ in })
        try await replay.start()
        try await Task.sleep(for: .seconds(3))
        let file = folder.url.appending(path: "movie.mp4")
        let result = try await replay.save(to: file).result, movie = try await MovieContents(file)
        #expect((1.9...3.2).contains(result.seconds) && abs(movie.seconds - result.seconds) < 0.2)
        await replay.end()
    }

    @Test func itSaysWhenItEndsAndLeavesNothing() async throws {
        let screen = FakeScreen(), (endings, continuation) = AsyncStream.makeStream(of: RecordEnding.self)
        let replay = try Replay(job(), in: root, source: screen, ended: { continuation.yield($0) })
        try await replay.start()
        try await Task.sleep(for: .seconds(0.5))
        screen.end(.sourceGone)
        let ending = await endings.first { _ in true }
        #expect(ending == .sourceGone)
        #expect(try FileManager.default.contentsOfDirectory(atPath: root.path).isEmpty)
    }

    @Test func leftoversOfASuddenEndAreRemoved() throws {
        try FileManager.default.createDirectory(at: root.appending(path: "old/pictures"), withIntermediateDirectories: true)
        try Data("old".utf8).write(to: root.appending(path: "old/pictures/1"))
        Replay.removeLeftovers(in: root)
        #expect(!FileManager.default.fileExists(atPath: root.path))
        Replay.removeLeftovers(in: root)
    }

    @Test func refusesNonsense() throws {
        var wrong = job()
        wrong.recording.width = 0
        for job in [wrong, job(0), job(100_000)] {
            #expect(throws: RecordError.badInput) { try Replay(job, in: root, source: FakeScreen(), ended: { _ in }) }
        }
    }
}
