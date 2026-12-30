import AppKit
import Export
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// From an address to what the app does about it.
@Suite(.serialized) struct GuestDeskTests {
    private final class Bench {
        let store = TemporaryPreferences(), folder = TemporaryFolder()
        let captures: CaptureController
        private(set) var desk: GuestDesk!
        private(set) var shown: [StudioWindow] = []
        /// How often the app that was in front got that back.
        private(set) var returns = 0
        /// What the user does in the meantime.
        var meanwhile: () -> Void = {}
        private var time = ContinuousClock.now

        init() {
            let preferences = store.preferences
            preferences[Key.onboardingDone] = true
            preferences[Key.showThumbnail] = false
            let thumbnails = ThumbnailStack(preferences: preferences)
            let pasteboard = NSPasteboard(name: NSPasteboard.Name("screenshot-tests-guests"))
            let delivery = ImageDelivery(
                preferences: preferences, encoder: FailingEncoder(), thumbnails: thumbnails, pasteboard: pasteboard,
                recent: RecentFiles(root: folder.url))
            let movies = MovieDelivery(preferences: preferences, thumbnails: thumbnails, pasteboard: pasteboard)
            let environment = CaptureEnvironment(
                screens: { [SelectionScreen(display: FakeSource.left, windowFrame: FakeSource.left.frame)] }, pointer: { CGPoint(x: 100, y: 100) },
                present: { _, _ in })
            captures = CaptureController(source: FakeSource(), preferences: preferences, delivery: delivery, environment: environment)
            let history = HistoryKeeper(
                preferences: preferences, store: CaptureStore(root: folder.url.appending(path: "Captures")), reader: NoReader())
            desk = GuestDesk(
                preferences: preferences, captures: captures, recorder: RecordController(preferences: preferences, delivery: movies),
                replay: ReplayController(preferences: preferences, delivery: movies),
                opener: ImageOpener(preferences: preferences, history: history, backdrops: BackdropPictures(folder: folder.url)),
                door: Doorkeeper(now: { [unowned self] in time }),
                show: { [unowned self] in shown.append($0) },
                giveBack: { [unowned self] in
                    returns += 1
                    meanwhile()
                })
        }

        /// Long enough after the one before.
        func receive(_ command: OutsideCommand) {
            time += .seconds(1)
            desk.receive(command)
        }

        /// Everything that a command has started without waiting for anything has happened by then.
        func rest() async { try? await Task.sleep(for: .milliseconds(50)) }
    }

    @Test func selectionsBeginAsWithTheirShortcuts() async {
        let ways: [(command: OutsideCommand, purpose: SelectionSession.Purpose)] = [
            (.capture(.area, delay: 0), .image), (.capture(.window, delay: 0), .window),
            // Nothing has been captured yet, so there is no last area either.
            (.capture(.last, delay: 0), .image), (.capture(.text, delay: 0), .text), (.capture(.translation, delay: 0), .translation),
            (.selectRecording, .recording),
        ]
        let bench = Bench()
        bench.desk.open(turningAway: false)
        for (index, way) in ways.enumerated() {
            bench.receive(way.command)
            #expect(await eventually { bench.captures.currentSession != nil }, "\(way.command)")
            #expect(bench.captures.currentSession?.purpose == way.purpose, "\(way.command)")
            #expect(bench.returns == index + 1)
            bench.captures.currentSession?.cancel()
            #expect(bench.captures.isIdle)
        }
    }

    /// The shortcut would end the selection. Nobody else can, and nobody gets in between.
    @Test func whoeverSelectsIsLeftAlone() async {
        let bench = Bench()
        bench.desk.open(turningAway: false)
        bench.receive(.capture(.area, delay: 0))
        #expect(await eventually { bench.captures.currentSession != nil })
        for other in [OutsideCommand.capture(.area, delay: 0), .selectRecording, .stopRecording, .settings] { bench.receive(other) }
        await bench.rest()
        #expect(bench.captures.currentSession?.purpose == .image && bench.shown.isEmpty && bench.returns == 1)
        bench.captures.currentSession?.cancel()
    }

    @Test func itsOwnWindowsComeToTheFrontAnyway() async {
        let bench = Bench()
        bench.desk.open(turningAway: false)
        bench.receive(.history)
        #expect(await eventually { bench.shown == [.history] })
        bench.receive(.settings)
        #expect(await eventually { bench.shown == [.history, .settings(.general)] })
        #expect(bench.returns == 0 && bench.captures.isIdle)
    }

    /// While the other app gets the front back, the user may be faster.
    @Test func theUserComesFirst() async {
        let bench = Bench()
        bench.desk.open(turningAway: false)
        bench.meanwhile = { [unowned bench] in bench.captures.start(.window) }
        bench.receive(.capture(.text, delay: 0))
        #expect(await eventually { bench.captures.currentSession != nil })
        await bench.rest()
        #expect(bench.captures.currentSession?.purpose == .window)
        bench.captures.currentSession?.cancel()
    }

    @Test func nothingIsLostOnTheWayUp() async {
        let bench = Bench()
        bench.receive(.history)
        await bench.rest()
        #expect(bench.shown.isEmpty)
        bench.desk.open(turningAway: false)
        #expect(await eventually { bench.shown == [.history] })
    }
}

private nonisolated struct NoReader: TextReading {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult { ReadResult() }
}
