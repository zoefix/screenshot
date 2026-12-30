import AppKit
import Export
import ScreenshotKit

/// Records an area or a display: from the choice of what is to be in it to the finished movie. One at a time.
final class RecordController {
    enum Phase: Equatable {
        case idle
        /// The area is chosen, and the bar offers what can be recorded.
        case ready
        case counting, starting
        case running(isPaused: Bool)
        case finishing
    }

    private(set) var phase = Phase.idle { didSet { if phase != oldValue { onChange?() } } }
    /// Of the movie so far.
    private(set) var seconds = 0.0
    /// The phase has changed, or a second has passed.
    var onChange: (() -> Void)?
    var onPermissionMissing: (() -> Void)?

    private let preferences: Preferences
    private let delivery: MovieDelivery
    private var target: RecordTarget?
    private var bar: RecordBar?
    private var frame: RecordFrame?
    private var countdown: Countdown?
    private var rings: ClickRings?
    private var client: RecorderClient?
    private var workshop: MovieWorkshop?
    private var observation: AnyObject?

    init(preferences: Preferences, delivery: MovieDelivery) {
        self.preferences = preferences
        self.delivery = delivery
    }

    var isRunning: Bool { if case .running = phase { true } else { false } }

    /// Shows what will be recorded and how.
    func prepare(_ selection: Selection) {
        guard phase == .idle || phase == .ready else { return NSSound.beep() }
        clear()
        guard let target = RecordTarget(selection) else { return NSSound.beep() }
        self.target = target
        let bar = RecordBar(preferences: preferences)
        bar.onAction = { [weak self] in self?.perform($0) }
        self.bar = bar
        if !target.isWholeDisplay {
            frame = RecordFrame(around: target)
            frame?.appear()
        }
        bar.showOptions(for: target)
        observation = preferences.observe { [weak self] name in
            guard name.hasPrefix("record."), self?.phase == .ready else { return }
            self?.bar?.refresh()
            self?.listen()
        }
        phase = .ready
        listen()
    }

    /// Shows how loud the microphone is as long as nothing is recorded, once the user has allowed it.
    private func listen() {
        let isWanted = preferences[Key.recordMicrophone] && preferences[Key.microphonePermission] == .granted && !preferences[Key.recordFormat].movie.isAnimation
        guard isWanted else {
            client?.close()
            client = nil
            bar?.show(level: nil)
            return
        }
        let client = client ?? RecorderClient()
        client.onLevel = { [weak self] in self?.bar?.show(level: $0) }
        client.onEnd = { [weak self] _, _ in self?.client = nil }
        self.client = client
        Task { await client.listen(to: preferences[Key.microphone]) }
    }

    /// What the shortcut does while a recording is under way. Returns false when there is none.
    func toggle() -> Bool {
        switch phase {
        case .idle: return false
        case .ready: count()
        case .counting: countdown?.cancel()
        case .starting, .finishing: break
        case .running: stop()
        }
        return true
    }

    func perform(_ action: RecordBar.Action) {
        switch (action, phase) {
        case (.start, .ready): count()
        case (.cancel, .ready): clear()
        case (.stop, .running): stop()
        case (.pause, .running(let isPaused)): setPaused(!isPaused)
        case (.restart, .running): restart()
        case (.discard, .running): discard()
        case (.microphone, .ready): Task { await requestMicrophone() }
        default: break
        }
    }

    /// The microphone goes off again when the user does not allow it, so nobody records in silence by mistake.
    func requestMicrophone() async {
        guard !(await RecorderClient.requestMicrophone(preferences)) else { return phase == .ready ? listen() : () }
        preferences[Key.recordMicrophone] = false
        Toast.show(L("record.microphone.denied"), symbol: "mic.slash", seconds: 6)
    }

    // MARK: Beginning

    private func count() {
        guard let target else { return }
        let seconds = preferences[Key.recordCountdown]
        guard seconds > 0 else { return begin() }
        phase = .counting
        bar?.orderOut(nil)
        countdown = Countdown(seconds: seconds, center: CGPoint(x: target.area.midX, y: target.area.midY), clickSkips: true) { [weak self] finished in
            guard let self else { return }
            countdown = nil
            if finished { return begin() }
            phase = .ready
            bar?.makeKeyAndOrderFront(nil)
        }
    }

    private func begin() {
        guard let target else { return }
        phase = .starting
        seconds = 0
        let options = RecordOptions(preferences), client = client ?? RecorderClient()
        client.onProgress = { [weak self] in self?.show($0) }
        client.onEnd = { [weak self] in self?.ended($0, $1) }
        self.client = client
        Task {
            do {
                let workshop = try MovieWorkshop(near: FileSaver.folder(preferences), preferences)
                self.workshop = workshop
                if preferences[Key.recordClicks] { rings = ClickRings(on: target.display) }
                let job = options.job(for: target, folder: try workshop.bookmark(), hidden: Self.ownProcesses, shown: rings.map { [$0.windowID] } ?? [])
                try await client.start(job)
                // On a whole display every control would be in the way. The menu bar has them all.
                if target.isWholeDisplay { bar?.orderOut(nil) } else { bar?.showControls() }
                frame?.show(isRecording: true)
                phase = .running(isPaused: false)
            } catch CaptureError.noPermission {
                clear()
                onPermissionMissing?()
            } catch {
                Log.capture.error("Recording did not begin: \(String(describing: error), privacy: .public)")
                clear()
                Toast.show(L("error.record.start"), symbol: "exclamationmark.triangle", seconds: 5)
            }
        }
    }

    /// Nothing that belongs to this app is recorded, apart from the rings.
    private static var ownProcesses: [Int32] {
        [getpid()] + NSRunningApplication.runningApplications(withBundleIdentifier: AppIdentity.studioBundleID).map(\.processIdentifier)
    }

    // MARK: While it runs

    private func show(_ progress: RecordProgress) {
        guard case .running(let isPaused) = phase else { return }
        bar?.show(progress, isPaused: isPaused)
        let hasTicked = Int(progress.seconds) != Int(seconds)
        seconds = progress.seconds
        if hasTicked { onChange?() }
    }

    private func setPaused(_ isPaused: Bool) {
        phase = .running(isPaused: isPaused)
        Task { await client?.setPaused(isPaused) }
    }

    private func restart() {
        Task {
            await client?.discard()
            release()
            bar?.show(level: nil)
            begin()
        }
    }

    private func discard() {
        phase = .finishing
        Task {
            await client?.discard()
            clear()
        }
    }

    // MARK: Ending

    func stop() {
        guard isRunning, let client else { return }
        phase = .finishing
        rings?.stop()
        rings = nil
        frame?.disappear()
        bar?.showFinishing()
        Task {
            do {
                try await deliver(try await client.stop())
            } catch {
                failed(error)
            }
        }
    }

    private func ended(_ ending: RecordEnding, _ recorded: Recorded?) {
        guard isRunning || phase == .starting else { return }
        phase = .finishing
        frame?.disappear()
        let message = L("record.ended.\(ending.rawValue)")
        Toast.show(message, symbol: ending == .stoppedByUser ? "record.circle" : "exclamationmark.triangle", seconds: 5)
        guard let recorded else {
            // The service is gone, but the file may be there: it is complete up to the last second.
            workshop?.rescue(delivery)
            return clear()
        }
        Task {
            do { try await deliver(recorded) } catch { failed(error) }
        }
    }

    private func deliver(_ recorded: Recorded) async throws {
        guard let target, let workshop else { return clear() }
        let options = RecordOptions(preferences)
        try await delivery.deliver(recorded, from: workshop, options: options, target: target)
        clear()
    }

    private func failed(_ error: any Error) {
        Log.capture.error("Recording was not finished: \(String(describing: error), privacy: .public)")
        workshop?.rescue(delivery)
        clear()
        Toast.show(L("error.record.finish"), symbol: "exclamationmark.triangle", seconds: 6)
    }

    /// Everything that belongs to one recording, but not to the choice of what is recorded.
    private func release() {
        client?.close()
        client = nil
        rings?.stop()
        rings = nil
        workshop?.close()
        workshop = nil
    }

    private func clear() {
        release()
        countdown?.cancel()
        countdown = nil
        bar?.disappear()
        bar = nil
        frame?.disappear()
        frame = nil
        observation = nil
        target = nil
        seconds = 0
        phase = .idle
    }
}
