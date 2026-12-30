import CoreMedia
import CoreVideo
import Foundation
import IOSurface
import MovieKit
import ScreenshotKit
import Synchronization

/// What is left of a recording.
struct RecordOutcome: Sendable {
    var result: RecordResult
    /// A picture of it in small, BGRA.
    var poster: IOSurface?
}

/// One recording, from getting ready to the finished file. Whatever takes time happens before it begins, so that its first
/// picture is that of the moment in which the user has asked for it. All of it happens on one queue, the one on which the
/// pictures arrive.
actor Recording {
    private enum Phase { case ready, running, over }

    /// How often the app hears about the progress.
    private static let pulse = Duration.milliseconds(100)
    /// A picture that stays is written again after this time. The file is saved only as far as both picture and sound go.
    private static let longestStill = CMTime(value: 1, timescale: 1)
    /// How long to wait for the first picture of a display, in seconds.
    private static let patience = 5.0

    private nonisolated let queue = DispatchSerialQueue(label: AppIdentity.recorderBundleID + ".recording", qos: .userInteractive)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }

    private let job: RecordJob
    private let source: any RecordSource
    private let writer: MovieWriter
    private let report: @Sendable (RecordProgress) -> Void
    /// Called when it ends without being asked to.
    private let ended: @Sendable (RecordEnding, RecordOutcome?) -> Void

    private var phase = Phase.ready
    /// The source is on its way. Whoever ends the recording meanwhile leaves the source to `prepare`.
    private var isPreparing = false
    private var clock = MovieClock()
    private var meters: [RecordResult.Sound: LevelMeter]
    /// The picture on the screen, and when it was written.
    private var latest: (picture: CVPixelBuffer, written: CMTime)?
    private var poster: IOSurface?
    private var heartbeat: Task<Void, Never>?
    private var activity: (any NSObjectProtocol)?

    // Both follow the app at once, in the order in which it says so.
    private nonisolated let muted = Mutex<Set<RecordResult.Sound>>([])
    private nonisolated let wantedWindows: Mutex<[UInt32]>
    private var shownWindows: [UInt32]
    private var isChangingWindows = false

    init(
        _ job: RecordJob, in folder: URL, source: any RecordSource = ScreenStream(), report: @escaping @Sendable (RecordProgress) -> Void,
        ended: @escaping @Sendable (RecordEnding, RecordOutcome?) -> Void
    ) throws {
        guard job.isSensible else { throw RecordError.badInput }
        guard !DiskSpace.isShort(at: folder) else { throw RecordError.diskFull }
        self.job = job
        self.source = source
        self.report = report
        self.ended = ended
        shownWindows = job.shownWindows
        wantedWindows = Mutex(job.shownWindows)
        meters = Dictionary(uniqueKeysWithValues: job.sounds.map { ($0, LevelMeter()) })
        let format = VideoFormat(width: job.width, height: job.height, framesPerSecond: job.framesPerSecond, codec: job.codec)
        writer = try MovieWriter(file: folder.appending(path: "recording.mp4"), format: format, sounds: job.sounds)
    }

    /// Otherwise another one may take its place.
    var isRunning: Bool { phase == .running }

    // MARK: Commands

    /// Lets the pictures and sounds come in, without writing any of them.
    func prepare() async throws {
        // The system must not end the service while it waits for the user.
        stayActive([.userInitiatedAllowingIdleSystemSleep, .automaticTerminationDisabled, .suddenTerminationDisabled])
        isPreparing = true
        do {
            try await source.start(job, on: queue) { [weak self] event in
                // Only passed on, on the queue it has arrived on.
                nonisolated(unsafe) let event = event
                self?.assumeIsolated { $0.receive(event) }
            }
            isPreparing = false
        } catch {
            isPreparing = false
            phase = .over
            close()
            writer.cancel()
            throw error
        }
        guard phase == .ready else {
            await source.stop()
            writer.cancel()
            throw RecordError.empty
        }
        heartbeat = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.pulse)
                await self?.beat()
            }
        }
    }

    /// The movie begins now, with what is on the screen. Returns as soon as its first picture is written.
    func begin() async throws {
        guard phase == .ready, !isPreparing else { throw RecordError.badInput }
        phase = .running
        // From now on neither the display nor the Mac may fall asleep.
        stayActive([.userInitiated, .idleDisplaySleepDisabled, .automaticTerminationDisabled, .suddenTerminationDisabled])
        let asked = Self.now
        if let latest { show(latest.picture, at: asked) }
        while !hasPicture {
            guard phase == .running, (Self.now - asked).seconds < Self.patience else {
                await discard()
                throw RecordError.empty
            }
            try? await Task.sleep(for: .milliseconds(4))
        }
    }

    func setPaused(_ isPaused: Bool) {
        guard phase == .running else { return }
        if isPaused { return clock.pause(at: Self.now) }
        clock.resume(at: Self.now)
        // The screen may have changed during the pause, and stay as it is from now on.
        if let latest { show(latest.picture, at: Self.now) }
    }

    /// Silence takes the place of these sounds, so that their tracks go on and stay in step with the pictures.
    nonisolated func mute(_ sounds: Set<RecordResult.Sound>) { muted.withLock { $0 = sounds } }

    /// The windows of the app that belong into the picture from now on.
    nonisolated func show(windows: [UInt32]) {
        wantedWindows.withLock { $0 = windows }
        Task { await changeWindows() }
    }

    func stop() async throws -> RecordOutcome { try await finish(at: Self.now) }

    func discard() async {
        guard phase != .over else { return }
        phase = .over
        close()
        guard !isPreparing else { return }
        await source.stop()
        writer.cancel()
    }

    /// One change after the other. Of those that come meanwhile, only the last one counts.
    private func changeWindows() async {
        guard !isChangingWindows, !isPreparing else { return }
        isChangingWindows = true
        while phase != .over {
            let wanted = wantedWindows.withLock { $0 }
            guard wanted != shownWindows else { break }
            shownWindows = wanted
            try? await source.show(windows: wanted)
        }
        isChangingWindows = false
    }

    // MARK: Samples

    private func receive(_ event: StreamEvent) {
        guard phase != .over else { return }
        switch event {
        case .picture(let sample): if let picture = sample.imageBuffer { show(picture, at: sample.presentationTimeStamp) }
        case .sound(let sample, let sound): hear(sample, of: sound)
        case .end(let ending): end(ending)
        }
    }

    private func show(_ picture: CVPixelBuffer, at time: CMTime) {
        var written = latest?.written ?? .negativeInfinity
        defer { latest = (picture, written) }
        // Until it begins or goes on, this is only what the screen looks like if nothing changes until then.
        guard phase == .running, !clock.isPaused else { return }
        clock.begin(at: time)
        // One from right before the beginning or the end of a pause came late. It is what the screen shows now.
        let place = clock.time(of: time) ?? clock.length(at: Self.now)
        if writer.append(picture, at: place) { written = place }
        if poster == nil { poster = Poster.make(of: picture) }
    }

    private func hear(_ sample: CMSampleBuffer, of sound: RecordResult.Sound) {
        let isMuted = muted.withLock { $0.contains(sound) }
        if !isMuted { meters[sound]?.listen(to: sample) }
        guard phase == .running, let time = clock.time(of: sample.presentationTimeStamp, lasting: sample.duration) else { return }
        if isMuted { writer.appendSilence(of: sound, until: time + sample.duration) } else { writer.append(sample, of: sound, at: time) }
    }

    private var hasPicture: Bool { latest.map { $0.written >= .zero } ?? false }

    private func beat() {
        guard phase != .over else { return }
        let length = clock.length(at: Self.now)
        if phase == .running {
            guard !DiskSpace.isShort(at: writer.file.deletingLastPathComponent()) else { return end(.diskFull) }
            guard writer.error == nil else { return end(.failed) }
            if let latest, !clock.isPaused, length - latest.written >= Self.longestStill { show(latest.picture, at: Self.now) }
            if clock.hasBegun { writer.catchUp(with: length) }
        }
        report(RecordProgress(
            seconds: length.seconds, bytes: phase == .running ? size : 0, systemLevel: meters[.system]?.take(),
            microphoneLevel: meters[.microphone]?.take()))
    }

    // MARK: The end

    /// Without anybody having asked for it.
    private func end(_ ending: RecordEnding) {
        let time = Self.now
        Task {
            let outcome = try? await finish(at: time)
            ended(ending, outcome)
        }
    }

    private func finish(at time: CMTime) async throws -> RecordOutcome {
        guard phase != .over else { throw RecordError.empty }
        phase = .over
        close()
        guard !isPreparing else { throw RecordError.empty }
        await source.stop()
        guard clock.hasBegun else {
            writer.cancel()
            throw RecordError.empty
        }
        let length = clock.length(at: time), frame = CMTime(value: 1, timescale: CMTimeScale(job.framesPerSecond))
        // A movie ends with its last picture, and that may have been there for a while.
        if let latest, length - latest.written > frame { writer.append(latest.picture, at: length - frame) }
        latest = nil
        do {
            try await writer.finish(at: length)
        } catch {
            // The second-by-second copy on the disk is still there and can be played.
            guard size > 0 else { throw error }
        }
        let result = RecordResult(
            file: writer.file.lastPathComponent, seconds: length.seconds, bytes: size, width: job.width, height: job.height, sounds: writer.sounds)
        return RecordOutcome(result: result, poster: poster)
    }

    private func close() {
        heartbeat?.cancel()
        heartbeat = nil
        if let activity { ProcessInfo.processInfo.endActivity(activity) }
        activity = nil
    }

    private func stayActive(_ options: ProcessInfo.ActivityOptions) {
        let before = activity
        activity = ProcessInfo.processInfo.beginActivity(options: options, reason: "Recording the screen")
        if let before { ProcessInfo.processInfo.endActivity(before) }
    }

    private var size: Int64 {
        let attributes = try? FileManager.default.attributesOfItem(atPath: writer.file.path)
        return (attributes?[.size] as? NSNumber)?.int64Value ?? 0
    }

    /// All samples carry the time of this clock.
    private static var now: CMTime { CMClock.hostTimeClock.time }
}
