import AppKit
import Export
import ScreenshotKit

/// Keeps the last seconds of a display for as long as the user wants it, whatever happens to the Mac meanwhile. The recorder
/// service does the work, and this decides when it does it and of what.
final class ReplayController {
    private struct Plan: Equatable {
        var display: Display
        var options: RecordOptions
        var seconds: Int
    }

    /// How long to wait after a failure, in seconds. The last one counts for all that follow.
    private static let pauses = [2.0, 5, 15, 60]
    /// After this time a failure has nothing to do with the one before.
    private static let calm = Duration.seconds(60)

    /// The user has switched it on, but the app may not see the screen.
    var onPermissionMissing: (() -> Void)?
    /// A recording comes first.
    var isPaused = false { didSet { if isPaused != oldValue { follow() } } }

    private let preferences: Preferences
    private let delivery: MovieDelivery
    private let surroundings: any ReplaySurroundings
    private let makeClient: @MainActor () -> any ReplayKeeping
    private let pause: @MainActor (Double) async -> Void

    private var client: (any ReplayKeeping)?
    /// What the client keeps, or is about to.
    private var plan: Plan?
    /// Since when it has been keeping something. Nil until it does.
    private var beginning: ContinuousClock.Instant?
    private var retry: Task<Void, Never>?
    private var failures = 0
    private var isSaving = false
    private var observation: AnyObject?

    /// Checks bring a service and displays of their own, and never wait.
    init(
        preferences: Preferences, delivery: MovieDelivery, surroundings: any ReplaySurroundings = ScreenSurroundings(),
        makeClient: @escaping @MainActor () -> any ReplayKeeping = { ReplayClient() },
        pause: @escaping @MainActor (Double) async -> Void = { try? await Task.sleep(for: .seconds($0)) }
    ) {
        self.preferences = preferences
        self.delivery = delivery
        self.surroundings = surroundings
        self.makeClient = makeClient
        self.pause = pause
    }

    /// Goes on if it was on when the app has quit.
    func begin() {
        surroundings.onChange = { [weak self] in self?.follow() }
        observation = preferences.observe { [weak self] in self?.changed($0) }
        follow()
    }

    var canSave: Bool { beginning != nil && !isSaving }

    // MARK: On and off

    func toggle() {
        preferences[Key.replay].toggle()
        if preferences[Key.replay], surroundings.isAllowed {
            Toast.show(L("replay.on", preferences[Key.replaySeconds]), symbol: "gobackward", seconds: 4)
        }
    }

    private func changed(_ name: String) {
        switch name {
        case Key.replay.name:
            failures = 0
            if preferences[Key.replay] {
                // The display the user is looking at in this moment.
                preferences[Key.replayDisplay] = surroundings.currentDisplay
                if !surroundings.isAllowed { onPermissionMissing?() }
            }
            follow()
        case Key.replaySeconds.name, Key.screenPermission.name, Key.microphonePermission.name: follow()
        case _ where name.hasPrefix("record."): follow()
        default: break
        }
    }

    /// Something has changed, here or in the world. Does nothing when that makes no difference.
    private func follow() {
        surroundings.isWatching = preferences[Key.replay]
        let wanted = makePlan()
        // What is being saved has to be finished first.
        guard wanted != plan, !isSaving else { return }
        stop()
        guard let wanted else { return }
        start(wanted)
    }

    /// Nil when nothing is to be kept at the moment.
    private func makePlan() -> Plan? {
        guard preferences[Key.replay], !isPaused, surroundings.isAllowed, surroundings.isAwake else { return nil }
        let displays = surroundings.displays
        // While the display is not connected, the main one takes its place.
        guard let display = displays.first(where: { $0.id == preferences[Key.replayDisplay] }) ?? displays.first else { return nil }
        return Plan(display: display.display, options: .allowed(preferences), seconds: preferences[Key.replaySeconds])
    }

    private func start(_ plan: Plan) {
        let client = makeClient()
        client.onEnd = { [weak self, weak client] ending in
            guard let self, self.client === client else { return }
            ended(ending)
        }
        self.client = client
        self.plan = plan
        var job = plan.options.job(for: RecordTarget(whole: plan.display), folder: Data(), hidden: [getpid()], shown: [])
        // It runs all day, and nobody watches it for its beauty.
        job.framesPerSecond = min(job.framesPerSecond, 30)
        Task {
            do {
                try await client.start(ReplayJob(recording: job, seconds: plan.seconds))
                if self.client === client { beginning = .now }
            } catch {
                guard self.client === client else { return }
                Log.capture.error("Replay did not begin: \(String(describing: error), privacy: .public)")
                tryAgain()
            }
        }
    }

    private func stop() {
        retry?.cancel()
        retry = nil
        client?.onEnd = nil
        client?.close()
        (client, plan, beginning) = (nil, nil, nil)
    }

    // MARK: When it ends by itself

    private func ended(_ ending: RecordEnding) {
        switch ending {
        case .stoppedByUser: turnOff(L("replay.stopped"))
        case .diskFull: turnOff(L("replay.diskFull"))
        case .sourceGone, .failed: tryAgain()
        }
    }

    private func turnOff(_ reason: String) {
        stop()
        preferences[Key.replay] = false
        Toast.show(reason, symbol: "gobackward", seconds: 7)
    }

    /// Whatever has gone wrong, the user wants it to go on.
    private func tryAgain() {
        if let beginning, .now - beginning > Self.calm { failures = 0 }
        let seconds = Self.pauses[min(failures, Self.pauses.count - 1)]
        failures += 1
        client?.onEnd = nil
        client?.close()
        (client, beginning) = (nil, nil)
        // The plan stays, so that nothing begins before its time unless something has changed.
        retry = Task {
            await pause(seconds)
            guard !Task.isCancelled else { return }
            retry = nil
            plan = nil
            follow()
        }
    }

    // MARK: Saving

    /// Makes a movie of the last seconds. The replay goes on meanwhile.
    func save() {
        guard !isSaving else { return }
        guard let client, let plan, beginning != nil else {
            return Toast.show(preferences[Key.replay] ? L("replay.nothing") : L("replay.off"), symbol: "gobackward", seconds: 5)
        }
        isSaving = true
        Toast.show(L("replay.saving"), symbol: "gobackward", seconds: 3)
        Task {
            do {
                let workshop = try MovieWorkshop(near: FileSaver.folder(preferences), preferences)
                defer { workshop.close() }
                let recorded = try await client.save(in: workshop.bookmark())
                try await delivery.deliver(recorded, from: workshop, options: plan.options, target: RecordTarget(whole: plan.display))
            } catch {
                Log.capture.error("Replay was not saved: \(String(describing: error), privacy: .public)")
                Toast.show(L("replay.failed"), symbol: "exclamationmark.triangle", seconds: 5)
            }
            isSaving = false
            follow()
        }
    }
}
