import AppKit
import Export
import ScreenshotKit

/// Records an area or a display: from the choice of what is to be in it to the finished movie. One at a time.
final class RecordController {
    enum Phase: Equatable {
        case idle
        /// The area is chosen, and the bar offers what can be recorded. The service gets everything ready meanwhile.
        case ready
        case counting, starting
        case running(isPaused: Bool)
        case finishing
    }

    private(set) var phase = Phase.idle {
        didSet {
            guard phase != oldValue else { return }
            overlays?.isLive = phase == .running(isPaused: false)
            onChange?()
        }
    }
    /// Of the movie so far.
    private(set) var seconds = 0.0
    /// The phase has changed, or a second has passed.
    var onChange: (() -> Void)?
    var onPermissionMissing: (() -> Void)?

    private let preferences: Preferences
    private let delivery: MovieDelivery
    private let menus: RecordMenus
    private var target: RecordTarget?
    private var bar: RecordBar?
    private var frame: RecordFrame?
    private var countdown: Countdown?
    private var overlays: RecordOverlays?
    private var client: RecorderClient?
    private var workshop: MovieWorkshop?
    private var observation: AnyObject?
    /// The user is being asked for something.
    private var question: Task<Void, Never>?
    /// The tools for drawing are out of the way until the recording runs.
    private var drawsAgain = false

    init(preferences: Preferences, delivery: MovieDelivery, devices: CaptureDeviceList = CaptureDeviceList()) {
        self.preferences = preferences
        self.delivery = delivery
        menus = RecordMenus(preferences: preferences, devices: devices)
    }

    var isRunning: Bool { if case .running = phase { true } else { false } }

    /// From its beginning until the movie is where it belongs. Nothing else should keep the encoder busy meanwhile.
    var isBusy: Bool { isRunning || phase == .starting || phase == .finishing }

    /// Shows what will be recorded and how.
    func prepare(_ selection: Selection) {
        guard phase == .idle || phase == .ready else { return NSSound.beep() }
        clear()
        guard let target = RecordTarget(selection) else { return NSSound.beep() }
        self.target = target
        menus.devices.refresh()
        let bar = RecordBar(preferences: preferences, menus: menus)
        bar.onAction = { [weak self] in self?.perform($0) }
        self.bar = bar
        if !target.isWholeDisplay {
            frame = RecordFrame(around: target)
            frame?.appear()
        }
        bar.showOptions(for: target)
        let overlays = RecordOverlays(for: target, preferences: preferences, menus: menus)
        overlays.drawing.anchor = { [weak bar] in bar?.isVisible == true ? bar : nil }
        overlays.onChange = { [weak self] in self?.windowsChanged() }
        overlays.onDrawing = { [weak self] in self?.drawingChanged() }
        overlays.onKeysMissing = { [weak self] in self?.showKeysMissing() }
        self.overlays = overlays
        observation = preferences.observe { [weak self] in self?.changed($0) }
        phase = .ready
        overlays.follow()
        getReady()
        ask()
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
        case (.mute(let sounds), .running): client?.mute(sounds)
        case (.draw, .ready), (.draw, .running): overlays?.drawing.toggle()
        default: break
        }
    }

    // MARK: Drawing

    var canDraw: Bool { isRunning || phase == .ready }
    var isDrawing: Bool { overlays?.drawing.isDrawing == true }

    private func drawingChanged() {
        bar?.show(isDrawing: isDrawing)
        // The keyboard comes back, so that Return and Escape do what the bar says.
        if !isDrawing, phase == .ready { bar?.makeKeyAndOrderFront(nil) }
    }

    // MARK: Getting ready

    /// Everything that takes time happens while the user is still choosing, so that the movie can begin at once.
    private func getReady() {
        guard phase == .ready || phase == .counting, let job = try? makeJob() else { return }
        let client = client ?? makeClient()
        self.client = client
        client.prepare(job)
    }

    private func makeJob() throws -> RecordJob {
        guard let target else { throw CaptureError.failed("no target") }
        let workshop = try workshop ?? MovieWorkshop(near: FileSaver.folder(preferences), preferences)
        self.workshop = workshop
        return RecordOptions.allowed(preferences).job(
            for: target, folder: try workshop.bookmark(), hidden: Self.ownProcesses, shown: overlays?.windows ?? [])
    }

    private func makeClient() -> RecorderClient {
        let client = RecorderClient()
        client.onProgress = { [weak self] in self?.show($0) }
        client.onEnd = { [weak self] in self?.ended($0, $1) }
        client.onFailure = { [weak self] error in
            // Anything else is tried again when the recording begins.
            guard case CaptureError.noPermission = error, let self, phase == .ready else { return }
            clear()
            onPermissionMissing?()
        }
        return client
    }

    /// Nothing that belongs to this app is recorded, apart from the windows that are made for it.
    private static var ownProcesses: [Int32] {
        [getpid()] + NSRunningApplication.runningApplications(withBundleIdentifier: AppIdentity.studioBundleID).map(\.processIdentifier)
    }

    private func windowsChanged() {
        guard let overlays else { return }
        client?.show(windows: overlays.windows)
    }

    /// The user has changed what is recorded, here or in the settings, or what this app may use.
    private func changed(_ name: String) {
        guard name.hasPrefix("record.") || name.hasPrefix("state.") else { return }
        overlays?.follow()
        bar?.refresh()
        getReady()
        switch name {
        case Key.recordMicrophone.name, Key.recordCamera.name, Key.recordFormat.name: if needsMicrophone || needsCamera { ask() }
        case Key.recordKeys.name: if needsKeys { Task { await requestKeys() } }
        default: break
        }
    }

    // MARK: What the user has to allow

    /// Animations are silent.
    private var needsMicrophone: Bool {
        preferences[Key.recordMicrophone] && preferences[Key.microphonePermission] != .granted && !preferences[Key.recordFormat].movie.isAnimation
    }
    private var needsCamera: Bool { preferences[Key.recordCamera] && preferences[Key.cameraPermission] != .granted }
    private var needsKeys: Bool { preferences[Key.recordKeys] != .off && preferences[Key.keysPermission] != .granted }

    /// Asks for what is switched on and not allowed yet, one after the other.
    private func ask() {
        guard question == nil else { return }
        question = Task {
            await RecorderAccess.refresh(preferences)
            // Something else may be switched on while the user is still being asked. Every answer allows it or switches it off.
            while needsMicrophone || needsCamera {
                if needsMicrophone { await requestMicrophone() } else { await requestCamera() }
            }
            question = nil
        }
    }

    /// The microphone goes off again when the user does not allow it, so nobody records in silence by mistake.
    func requestMicrophone() async {
        guard !(await RecorderAccess.requestMicrophone(preferences)) else { return }
        preferences[Key.recordMicrophone] = false
        Toast.show(L("record.microphone.denied"), symbol: "mic.slash", seconds: 6)
    }

    func requestCamera() async {
        guard !(await RecorderAccess.requestCamera(preferences)) else { return }
        preferences[Key.recordCamera] = false
        Toast.show(L("record.camera.denied"), symbol: "video.slash", seconds: 6)
    }

    /// The keys stay on: they appear as soon as the user has allowed it in the system's settings. The first time the system
    /// itself offers to go there.
    func requestKeys() async {
        let hasAsked = preferences[Key.keysPermission] != .unknown
        guard !(await RecorderAccess.requestKeys(preferences)) else { return }
        showKeysMissing()
        if hasAsked { SystemSettings.openInputMonitoring() }
    }

    private func showKeysMissing() { Toast.show(L("record.keys.denied"), symbol: "keyboard", seconds: 7) }

    // MARK: Beginning

    private func count() {
        guard let target else { return }
        let seconds = preferences[Key.recordCountdown]
        phase = .counting
        drawsAgain = isDrawing
        overlays?.drawing.stop()
        guard seconds > 0 else { return begin() }
        bar?.orderOut(nil)
        countdown = Countdown(seconds: seconds, center: CGPoint(x: target.area.midX, y: target.area.midY), clickSkips: true) { [weak self] finished in
            guard let self else { return }
            countdown = nil
            if finished { return begin() }
            phase = .ready
            bar?.makeKeyAndOrderFront(nil)
            drawAgain()
        }
    }

    private func drawAgain() {
        if drawsAgain { overlays?.drawing.start() }
        drawsAgain = false
        bar?.show(isDrawing: isDrawing)
    }

    private func begin() {
        let asked = ContinuousClock.now
        phase = .starting
        seconds = 0
        Task {
            do {
                // Until the user has answered, nobody knows whether there will be a voice in it.
                await question?.value
                guard let target else { return }
                let job = try makeJob(), client = client ?? makeClient()
                self.client = client
                workshop?.remember()
                try await client.start(job)
                Log.capture.notice("Recording began after \(Int((ContinuousClock.now - asked) / .milliseconds(1))) ms")
                // On a whole display every control would be in the way. The menu bar has them all.
                if target.isWholeDisplay { bar?.orderOut(nil) } else { bar?.showControls(sounds: job.sounds) }
                frame?.show(isRecording: true)
                phase = .running(isPaused: false)
                announceBeginning()
                drawAgain()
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

    // MARK: While it runs

    private func show(_ progress: RecordProgress) {
        guard case .running(let isPaused) = phase else {
            if phase == .ready { bar?.show(level: progress.microphoneLevel ?? 0) }
            return
        }
        bar?.show(progress, isPaused: isPaused)
        let hasTicked = Int(progress.seconds) != Int(seconds)
        seconds = progress.seconds
        if hasTicked { onChange?() }
    }

    private func setPaused(_ isPaused: Bool) {
        phase = .running(isPaused: isPaused)
        Task { await client?.setPaused(isPaused) }
        Announcement.say(L(isPaused ? "access.record.paused" : "access.record.running"))
    }

    /// And how to end it, because on a whole display there is nothing to be found that would.
    private func announceBeginning() {
        let stop = preferences[Key.recordShortcut].map { L("record.stop") + ": " + SpokenKeys.text(for: $0.displayText) }
        Announcement.say([L("access.record.running"), stop].compactMap(\.self).joined(separator: ". "))
    }

    /// What is on the screen stays there, also what was drawn. Only the movie begins again.
    private func restart() {
        let old = (client: client, workshop: workshop)
        old.client?.onProgress = nil
        old.client?.onEnd = nil
        (client, workshop) = (nil, nil)
        drawsAgain = isDrawing
        bar?.show(RecordProgress(seconds: 0, bytes: 0), isPaused: false)
        begin()
        Task {
            await old.client?.discard()
            old.workshop?.close()
        }
    }

    private func discard() {
        phase = .finishing
        Announcement.say(L("access.record.discarded"))
        Task {
            await client?.discard()
            clear()
        }
    }

    // MARK: Ending

    func stop() {
        guard isRunning, let client else { return }
        phase = .finishing
        Announcement.say(L("record.finishing"))
        frame?.disappear()
        bar?.showFinishing()
        Task {
            do {
                try await deliver(try await client.stop())
            } catch {
                failed(error)
            }
        }
        // The service hears of it first, or the end of the movie would show how the windows go away.
        Task { closeOverlays() }
    }

    private func ended(_ ending: RecordEnding, _ recorded: Recorded?) {
        guard isRunning || phase == .starting else { return }
        phase = .finishing
        closeOverlays()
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
        try await delivery.deliver(recorded, from: workshop, options: RecordOptions(preferences), target: target)
        clear()
    }

    private func failed(_ error: any Error) {
        Log.capture.error("Recording was not finished: \(String(describing: error), privacy: .public)")
        workshop?.rescue(delivery)
        clear()
        Toast.show(L("error.record.finish"), symbol: "exclamationmark.triangle", seconds: 6)
    }

    /// The light of the camera goes out.
    private func closeOverlays() {
        overlays?.close()
        overlays = nil
    }

    private func clear() {
        observation = nil
        closeOverlays()
        client?.close()
        client = nil
        workshop?.close()
        workshop = nil
        countdown?.cancel()
        countdown = nil
        bar?.disappear()
        bar = nil
        frame?.disappear()
        frame = nil
        target = nil
        drawsAgain = false
        seconds = 0
        phase = .idle
    }
}
