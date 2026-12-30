import CoreMedia
import CoreVideo
import Foundation
import MovieKit
import ScreenshotKit

/// Keeps the last seconds of a display, for days if need be. Nothing piles up: what was recorded goes to the disk every second
/// and is deleted as soon as it is too old, and whatever the system keeps for writing is renewed from time to time. All of it
/// happens on one queue, the one on which the pictures arrive.
actor Replay {
    /// Everything that may be left behind when the service comes to a sudden end is in here.
    static let root = FileManager.default.temporaryDirectory.appending(path: "Replay", directoryHint: .isDirectory)

    /// How often to look whether something is too old or has gone wrong. Seldom, because it goes on all day.
    private static let pulse = Duration.seconds(2)
    /// After this time another take begins. The old one goes as soon as the new one reaches back far enough.
    private static let longestTake = CMTime(value: 30 * 60, timescale: 1)
    /// How long to wait until the last moment is on the disk.
    private static let patience = CMTime(value: 4, timescale: 1)
    /// A sound that has not come after this time never will.
    private static let longestDelay = CMTime(value: 3, timescale: 1)
    /// More than what is asked for is kept. A movie begins with a whole segment, and nothing may go while its end is waited for.
    private static let margin = CMTime(value: 6, timescale: 1)

    private nonisolated let queue = DispatchSerialQueue(label: AppIdentity.recorderBundleID + ".replay", qos: .userInitiated)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }

    private let job: RecordJob
    private let length: CMTime
    private let folder: URL
    private let source: any RecordSource
    /// Called when it ends without being asked to.
    private let ended: @Sendable (RecordEnding) -> Void

    /// Usually one. The first of them reaches back the furthest.
    private var takes: [ReplayTake]
    /// The picture on the screen.
    private var latest: CVPixelBuffer?
    private var heartbeat: Task<Void, Never>?
    private var activity: (any NSObjectProtocol)?
    private var isOver = false
    /// The source is on its way. Whoever ends the replay meanwhile leaves the source to `start`.
    private var isStarting = false

    init(
        _ job: ReplayJob, in root: URL = Replay.root, source: any RecordSource = ScreenStream(), ended: @escaping @Sendable (RecordEnding) -> Void
    ) throws {
        guard job.recording.isSensible, (1...600).contains(job.seconds) else { throw RecordError.badInput }
        guard !DiskSpace.isShort(at: root.deletingLastPathComponent()) else { throw RecordError.diskFull }
        let folder = root.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        do {
            takes = [try ReplayTake(job.recording, in: folder)]
        } catch {
            try? FileManager.default.removeItem(at: folder)
            throw error
        }
        self.folder = folder
        self.job = job.recording
        self.source = source
        self.ended = ended
        length = CMTime(value: Int64(job.seconds), timescale: 1)
    }

    /// Before the first replay: what another process has not deleted because it came to a sudden end.
    static func removeLeftovers(in root: URL = Replay.root) { try? FileManager.default.removeItem(at: root) }

    func start() async throws {
        // The Mac may fall asleep, but the service must not be ended while it waits for something to happen.
        activity = ProcessInfo.processInfo.beginActivity(
            options: [.userInitiatedAllowingIdleSystemSleep, .automaticTerminationDisabled, .suddenTerminationDisabled],
            reason: "Keeping the last seconds")
        isStarting = true
        do {
            try await source.start(job, on: queue) { [weak self] event in
                // Only passed on, on the queue it has arrived on.
                nonisolated(unsafe) let event = event
                self?.assumeIsolated { $0.receive(event) }
            }
            isStarting = false
        } catch {
            isStarting = false
            await end()
            throw error
        }
        guard !isOver else {
            await source.stop()
            throw RecordError.empty
        }
        heartbeat = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.pulse, tolerance: .milliseconds(500))
                await self?.beat()
            }
        }
    }

    /// Makes a movie of the last seconds. The replay goes on meanwhile.
    func save(to file: URL) async throws -> RecordOutcome {
        guard latest != nil else { throw RecordError.empty }
        let moment = Self.now
        // What has just happened matters most, and it is still on its way to the disk. The next picture closes its segment, and on
        // a screen that does not change that has to be the same picture again.
        while let take = takes.first, !take.isComplete(until: moment), Self.now - moment < Self.patience {
            if let latest { take.show(latest, at: Self.now) }
            try await Task.sleep(for: .milliseconds(100))
        }
        guard let excerpt = try takes.first?.excerpt(from: moment - length, to: moment, in: folder) else { throw RecordError.empty }
        defer { excerpt.remove() }
        let poster = latest.flatMap { Poster.make(of: $0) }
        let sounds = try await excerpt.write(to: file), attributes = try FileManager.default.attributesOfItem(atPath: file.path)
        let result = RecordResult(
            file: file.lastPathComponent, seconds: excerpt.range.duration.seconds, bytes: (attributes[.size] as? NSNumber)?.int64Value ?? 0,
            width: job.width, height: job.height, sounds: sounds)
        return RecordOutcome(result: result, poster: poster)
    }

    /// Deletes everything that was kept.
    func end() async {
        guard !isOver else { return }
        isOver = true
        heartbeat?.cancel()
        heartbeat = nil
        if !isStarting { await source.stop() }
        takes.forEach { $0.close() }
        takes = []
        latest = nil
        try? FileManager.default.removeItem(at: folder)
        if let activity { ProcessInfo.processInfo.endActivity(activity) }
        activity = nil
    }

    // MARK: Samples

    private func receive(_ event: StreamEvent) {
        guard !isOver else { return }
        switch event {
        case .picture(let sample):
            guard let picture = sample.imageBuffer else { return }
            for take in takes { take.show(picture, at: sample.presentationTimeStamp) }
            latest = picture
        case .sound(let sample, let sound): for take in takes { take.hear(sample, of: sound) }
        case .end(let ending): end(ending)
        }
    }

    private func beat() {
        guard !isOver else { return }
        guard !DiskSpace.isShort(at: folder) else { return end(.diskFull) }
        let now = Self.now
        renew(at: now)
        for take in takes {
            take.fillSilence(until: now - Self.longestDelay)
            take.forget(before: now - length - Self.margin)
        }
    }

    private func renew(at now: CMTime) {
        if takes.contains(where: { $0.hasFailed }) {
            // An encoder may give up, for instance when the Mac was asleep. What it has written is gone, but the replay goes on.
            takes.forEach { $0.close() }
            takes = []
        } else if takes.count > 1, let start = takes[1].start, now - start > length + Self.margin {
            takes.removeFirst().close()
        }
        let isOld = takes.count == 1 && takes[0].start.map { now - $0 > Self.longestTake } == true
        guard takes.isEmpty || isOld else { return }
        guard let take = try? ReplayTake(job, in: folder) else { return takes.isEmpty ? end(.failed) : () }
        if let latest { take.show(latest, at: now) }
        takes.append(take)
    }

    /// Without anybody having asked for it.
    private func end(_ ending: RecordEnding) {
        Task {
            await end()
            ended(ending)
        }
    }

    /// All samples carry the time of this clock.
    private static var now: CMTime { CMClock.hostTimeClock.time }
}
