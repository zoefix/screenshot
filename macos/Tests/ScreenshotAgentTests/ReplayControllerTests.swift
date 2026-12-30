import AppKit
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// Stands in for the recorder service. Keeps what it was asked for.
private final class FakeReplay: ReplayKeeping {
    var onEnd: ((RecordEnding) -> Void)?
    private(set) var job: ReplayJob?
    private(set) var isClosed = false
    private(set) var saves = 0
    var failure: (any Error)?
    /// Lets a save take its time.
    var gate: Task<Void, Never>?

    func start(_ job: ReplayJob) async throws {
        self.job = job
        if let failure { throw failure }
    }

    func save(in folder: Data) async throws -> Recorded {
        saves += 1
        await gate?.value
        var isStale = false
        let folder = try URL(resolvingBookmarkData: folder, bookmarkDataIsStale: &isStale)
        try Data("replayed".utf8).write(to: folder.appending(path: "recording.mp4"))
        let result = RecordResult(file: "recording.mp4", seconds: 30, bytes: 8, width: 800, height: 600, sounds: [.system])
        return Recorded(result: result, poster: nil)
    }

    func close() { isClosed = true }
}

private final class FakeSurroundings: ReplaySurroundings {
    var onChange: (() -> Void)?
    var isWatching = false
    var isAllowed = true
    var isAwake = true { didSet { onChange?() } }
    var displays = [(id: "main", display: FakeSource.left), (id: "other", display: FakeSource.right)] { didSet { onChange?() } }
    var currentDisplay = "other"
}

@MainActor @Suite struct ReplayControllerTests {
    private final class Bench {
        let store = TemporaryPreferences(), surroundings = FakeSurroundings(), folder = TemporaryFolder()
        let pasteboard = NSPasteboard(name: NSPasteboard.Name("replay-\(UUID().uuidString)"))
        var clients: [FakeReplay] = []
        var pauses: [Double] = []
        /// How many of the next ones do not work.
        var failures = 0
        private(set) var controller: ReplayController!

        init() {
            let preferences = store.preferences
            preferences[Key.saveFolder] = folder.url.path
            preferences[Key.showThumbnail] = false
            let delivery = MovieDelivery(preferences: preferences, thumbnails: ThumbnailStack(preferences: preferences), pasteboard: pasteboard)
            controller = ReplayController(
                preferences: preferences, delivery: delivery, surroundings: surroundings,
                makeClient: { [unowned self] in
                    let client = FakeReplay()
                    if failures > 0 { client.failure = CaptureError.failed("test") }
                    failures = max(failures - 1, 0)
                    clients.append(client)
                    return client
                },
                pause: { [unowned self] in pauses.append($0) })
        }

        var preferences: Preferences { store.preferences }
        var current: FakeReplay? { clients.last.flatMap { $0.isClosed ? nil : $0 } }

        /// Changes of preferences are announced by the system, which takes a moment.
        func wait(_ what: Comment, until isTrue: () -> Bool) async {
            for _ in 0..<1_000 where !isTrue() { try? await Task.sleep(for: .milliseconds(10)) }
            #expect(isTrue(), what)
        }

        func switchOn() async {
            controller.begin()
            preferences[Key.replay] = true
            await wait("it is on") { controller.canSave }
        }

        var files: [String] { (try? FileManager.default.contentsOfDirectory(atPath: folder.url.path)) ?? [] }
    }

    @Test func itKeepsTheDisplayTheUserLooksAt() async throws {
        let bench = Bench()
        bench.preferences[Key.replaySeconds] = 60
        bench.preferences[Key.recordMicrophone] = true
        bench.controller.begin()
        #expect(bench.clients.isEmpty && !bench.surroundings.isWatching && !bench.controller.canSave)
        await bench.switchOn()
        let job = try #require(bench.current?.job)
        #expect(job.seconds == 60 && job.recording.source == .display(2) && job.recording.area == nil && job.recording.framesPerSecond == 30)
        #expect(job.recording.capturesSystemSound && job.recording.microphone == nil && job.recording.hiddenProcesses == [getpid()])
        #expect(bench.surroundings.isWatching && bench.preferences[Key.replayDisplay] == "other")
        bench.preferences[Key.replay] = false
        await bench.wait("nothing is left") { bench.current == nil && !bench.surroundings.isWatching }
    }

    @Test func aRecordingComesFirst() async {
        let bench = Bench()
        await bench.switchOn()
        bench.controller.isPaused = true
        #expect(bench.current == nil && !bench.controller.canSave && bench.preferences[Key.replay])
        bench.controller.isPaused = false
        await bench.wait("it goes on") { bench.controller.canSave }
        #expect(bench.clients.count == 2)
    }

    @Test func nobodyIsRecordedWhileTheMacSleepsOrIsLocked() async {
        let bench = Bench()
        await bench.switchOn()
        bench.surroundings.isAwake = false
        #expect(bench.current == nil)
        bench.surroundings.isAwake = true
        await bench.wait("it goes on") { bench.controller.canSave }
    }

    @Test func anUnpluggedDisplayIsReplacedUntilItComesBack() async {
        let bench = Bench()
        await bench.switchOn()
        let both = bench.surroundings.displays
        bench.surroundings.displays = [both[0]]
        await bench.wait("the main one") { bench.controller.canSave && bench.current?.job?.recording.source == .display(1) }
        bench.surroundings.displays = both
        await bench.wait("the chosen one") { bench.controller.canSave && bench.current?.job?.recording.source == .display(2) }
        #expect(bench.pauses.isEmpty)
    }

    /// Whatever goes wrong, it tries again, but not all the time.
    @Test func failuresDoNotEndIt() async {
        let bench = Bench()
        bench.failures = 6
        await bench.switchOn()
        #expect(bench.pauses == [2, 5, 15, 60, 60, 60] && bench.clients.count == 7 && bench.clients.dropLast().allSatisfy { $0.isClosed })
        bench.current?.onEnd?(.failed)
        await bench.wait("it goes on") { bench.controller.canSave }
        #expect(bench.preferences[Key.replay])
    }

    @Test(arguments: [RecordEnding.stoppedByUser, .diskFull]) func itGoesOffWhenThatIsWhatHelps(ending: RecordEnding) async {
        let bench = Bench()
        await bench.switchOn()
        bench.current?.onEnd?(ending)
        #expect(!bench.preferences[Key.replay] && bench.current == nil && bench.pauses.isEmpty)
    }

    @Test func onlyWhatMattersBeginsAnew() async throws {
        let bench = Bench()
        await bench.switchOn()
        bench.preferences[Key.cameraSize] = 200
        bench.preferences[Key.recordCountdown] = 5
        try await Task.sleep(for: .milliseconds(200))
        #expect(bench.clients.count == 1)
        bench.preferences[Key.recordSystemSound] = false
        await bench.wait("without sound") { bench.current?.job?.recording.capturesSystemSound == false }
    }

    @Test func itAsksForThePermission() async {
        let bench = Bench()
        var isMissing = false
        bench.surroundings.isAllowed = false
        bench.controller.onPermissionMissing = { isMissing = true }
        bench.controller.begin()
        bench.preferences[Key.replay] = true
        await bench.wait("the user hears of it") { isMissing }
        #expect(bench.clients.isEmpty)
    }

    @Test func savingMakesAMovieAndGoesOn() async throws {
        let bench = Bench()
        await bench.switchOn()
        bench.controller.save()
        #expect(!bench.controller.canSave, "one after the other")
        bench.controller.save()
        await bench.wait("there is a movie") { bench.files.count == 1 && bench.controller.canSave }
        #expect(bench.current?.saves == 1 && bench.clients.count == 1 && bench.files.first?.hasSuffix(".mp4") == true)
        #expect(bench.pasteboard.string(forType: .fileURL)?.hasSuffix("mp4") == true)
        #expect(bench.preferences[Key.unfinishedRecording].isEmpty)
    }

    /// The service would let go of what is being saved.
    @Test func nothingChangesWhileItIsSaved() async {
        let bench = Bench()
        await bench.switchOn()
        let (stream, continuation) = AsyncStream.makeStream(of: Void.self), first = bench.current
        first?.gate = Task { for await _ in stream {} }
        bench.controller.save()
        bench.controller.isPaused = true
        #expect(first?.isClosed == false)
        continuation.finish()
        await bench.wait("it is saved, and then the recording comes first") { bench.files.count == 1 && first?.isClosed == true }
        #expect(!bench.controller.canSave)
    }

    @Test func thereIsNothingToSaveWhileItIsOff() async throws {
        let bench = Bench()
        bench.controller.begin()
        bench.controller.save()
        try await Task.sleep(for: .milliseconds(50))
        #expect(bench.clients.isEmpty && bench.files.isEmpty)
    }
}
