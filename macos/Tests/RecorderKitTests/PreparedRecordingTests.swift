import CoreMedia
import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import RecorderKit

/// Everything that takes time happens before the user begins.
@Suite(.serialized, .timeLimit(.minutes(2))) struct PreparedRecordingTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    private func make(
        _ screen: FakeScreen, sound: Bool = false, microphone: String? = nil, report: @escaping @Sendable (RecordProgress) -> Void = { _ in }
    ) throws -> Recording {
        let job = RecordJob(
            source: .display(1), width: 320, height: 200, framesPerSecond: 30, capturesSystemSound: sound, microphone: microphone, shownWindows: [3],
            folder: try folder.bookmark())
        return try Recording(job, in: folder.url, source: screen, report: report, ended: { _, _ in })
    }

    @Test func itBeginsWithoutAGap() async throws {
        let steps = Mutex<[RecordProgress]>([])
        let recording = try make(FakeScreen(), sound: true, microphone: "") { step in steps.withLock { $0.append(step) } }
        try await recording.prepare()
        try await Task.sleep(for: .seconds(0.8))
        // The user sees how loud it is, but nothing of it is recorded.
        let before = steps.withLock { $0 }
        #expect(before.contains { ($0.microphoneLevel ?? 0) > 0.4 } && before.allSatisfy { $0.seconds == 0 && $0.bytes == 0 })
        let start = ContinuousClock.now
        try await recording.begin()
        // A few milliseconds, but a virtual machine takes as long as it takes.
        #expect(ContinuousClock.now - start < .milliseconds(400) || Machine.isVirtual)
        try await Task.sleep(for: .seconds(1))
        let result = try await recording.stop().result, most = seconds(since: start)
        let movie = try await MovieContents(folder.url.appending(path: result.file))
        #expect((0.9...most + 0.1).contains(result.seconds), "there were \(most) seconds")
        #expect(movie.firstPicture == 0)
        #expect(movie.sounds == 2)
        #expect(movie.pictures > (Machine.isVirtual ? 5 : 15))
        #expect(abs(movie.seconds - result.seconds) < 0.1)
    }

    /// Nothing moves any more, so no picture comes after the beginning.
    @Test func aStillScreenIsThereFromTheBeginning() async throws {
        let recording = try make(FakeScreen(moves: 0...0))
        try await recording.prepare()
        try await Task.sleep(for: .seconds(0.5))
        let start = ContinuousClock.now
        try await recording.begin()
        try await Task.sleep(for: .seconds(0.4))
        let result = try await recording.stop().result, most = seconds(since: start)
        let movie = try await MovieContents(folder.url.appending(path: result.file))
        #expect(movie.firstPicture == 0 && movie.pictures > 0 && Double(movie.pictures) < 2 + 3 * most)
        #expect((0.2...most + 0.1).contains(result.seconds))
    }

    @Test func whoeverChangesTheirMindLeavesNothing() async throws {
        let recording = try make(FakeScreen())
        try await recording.prepare()
        let isRunning = await recording.isRunning
        await recording.discard()
        #expect(!isRunning)
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.url.path).isEmpty)
        await #expect(throws: RecordError.self) { try await recording.begin() }
    }

    @Test func whatWasDiscardedCannotBePreparedAnyMore() async throws {
        let recording = try make(FakeScreen())
        await recording.discard()
        await #expect(throws: RecordError.empty) { try await recording.prepare() }
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.url.path).isEmpty)
    }

    @Test func theLastWindowsCount() async throws {
        let screen = FakeScreen(), recording = try make(screen)
        try await recording.prepare()
        recording.show(windows: [3])
        recording.show(windows: [3, 4])
        recording.show(windows: [5])
        for _ in 0..<1_000 where screen.shownWindows.withLock({ $0.last }) != [5] { try await Task.sleep(for: .milliseconds(10)) }
        let shown = screen.shownWindows.withLock { $0 }
        #expect(shown.last == [5] && !shown.contains([3]), "they were there from the beginning")
        await recording.discard()
    }

    @Test func aMutedSoundIsSilentButStaysInStep() async throws {
        let steps = Mutex<[RecordProgress]>([])
        let recording = try make(FakeScreen(), sound: true, microphone: "") { step in steps.withLock { $0.append(step) } }
        try await recording.prepare()
        recording.mute([.microphone])
        try await recording.begin()
        steps.withLock { $0 = [] }
        var levels: [Double] = []
        for _ in 0..<100 where levels.count < 6 {
            try await Task.sleep(for: .milliseconds(100))
            levels = steps.withLock { $0.dropFirst(2).map { Double($0.microphoneLevel ?? 1) } }
        }
        #expect(levels.count > 4 && levels.allSatisfy { $0 == 0 })
        let result = try await recording.stop().result, file = folder.url.appending(path: result.file)
        let peaks = try await loudness(of: file)
        #expect(result.sounds == [.system, .microphone] && peaks.count == 2)
        #expect(peaks[0] > 0.3 && peaks[1] < 0.01)
    }
}
