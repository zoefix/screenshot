import AVFoundation
import CoreGraphics
import IOSurface
import ScreenshotKit
import Synchronization

/// What one connection asks for: a recording, what is shown in it, or a replay.
final class RecorderSession: NSObject, RecorderProtocol, Sendable {
    private let recording = Mutex<Recording?>(nil)
    private let replay = Mutex<Replay?>(nil)
    private let camera = Mutex<CameraFeed?>(nil)
    private let keyboard = Mutex<KeyListener?>(nil)
    /// The connection is gone. What was still getting ready then has to go as well.
    private let isOver = Mutex(false)
    /// Proxies may be called from any thread.
    private nonisolated(unsafe) let observer: (any RecorderObserver)?

    init(observer: (any RecorderObserver)?) { self.observer = observer }

    /// Whatever has been begun ends here, and a movie is finished if that has not happened yet.
    func end() async {
        isOver.withLock { $0 = true }
        camera.withLock { camera in
            camera?.stop()
            camera = nil
        }
        keyboard.withLock { keyboard in
            keyboard?.stop()
            keyboard = nil
        }
        await currentReplay?.end()
        _ = try? await current?.stop()
        letGo()
    }

    /// They know this object, too, so none of them would ever go away. The process may live for days because of another one.
    private func letGo() {
        replay.withLock { $0 = nil }
        recording.withLock { $0 = nil }
    }

    func ping(reply: @escaping @Sendable () -> Void) { reply() }

    // MARK: What the user allows

    func requestMicrophone(reply: @escaping @Sendable (Bool) -> Void) {
        AVCaptureDevice.requestAccess(for: .audio, completionHandler: reply)
    }

    func requestCamera(reply: @escaping @Sendable (Bool) -> Void) {
        AVCaptureDevice.requestAccess(for: .video, completionHandler: reply)
    }

    func requestKeys(reply: @escaping @Sendable (Bool) -> Void) { reply(CGPreflightListenEventAccess() || CGRequestListenEventAccess()) }

    func permissions(reply: @escaping @Sendable (Data?) -> Void) { reply(try? JSONEncoder().encode(Permissions.current)) }

    func devices(reply: @escaping @Sendable (Data?) -> Void) { reply(try? JSONEncoder().encode(Permissions.devices)) }

    // MARK: The recording

    func prepare(_ job: Data, reply: @escaping @Sendable (String?) -> Void) {
        Task {
            do {
                try await prepare(JSONDecoder().decode(RecordJob.self, from: job))
                reply(nil)
            } catch {
                reply(Self.reason(for: error))
            }
        }
    }

    private func prepare(_ job: RecordJob) async throws {
        if let current {
            guard await !current.isRunning else { throw RecordError.badInput }
            await current.discard()
        }
        let new = try Recording(
            job, in: URL(sharedFolder: job.folder),
            report: { [self] progress in
                if let progress = try? JSONEncoder().encode(progress) { observer?.recordingProgressed(progress) }
            },
            ended: { [self] ending, outcome in
                observer?.recordingEnded(ending.rawValue, result: outcome.flatMap { try? JSONEncoder().encode($0.result) }, poster: outcome?.poster)
            })
        recording.withLock { $0 = new }
        try await new.prepare()
        guard isOver.withLock({ $0 }) else { return }
        await new.discard()
        letGo()
    }

    func start(reply: @escaping @Sendable (String?) -> Void) {
        Task {
            do {
                guard let current else { throw RecordError.empty }
                try await current.begin()
                reply(nil)
            } catch {
                reply(Self.reason(for: error))
            }
        }
    }

    func setPaused(_ isPaused: Bool, reply: @escaping @Sendable () -> Void) {
        Task {
            await current?.setPaused(isPaused)
            reply()
        }
    }

    func show(windows: Data) {
        if let windows = try? JSONDecoder().decode([UInt32].self, from: windows) { current?.show(windows: windows) }
    }

    func mute(_ sounds: Data) {
        if let sounds = try? JSONDecoder().decode(Set<RecordResult.Sound>.self, from: sounds) { current?.mute(sounds) }
    }

    func stop(reply: @escaping @Sendable (Data?, IOSurface?, String?) -> Void) {
        Task {
            await answer(reply) {
                guard let current else { throw RecordError.empty }
                return try await current.stop()
            }
        }
    }

    func discard(reply: @escaping @Sendable () -> Void) {
        Task {
            await current?.discard()
            reply()
        }
    }

    // MARK: What is shown in it

    func watch(camera identifier: String) {
        let new = CameraFeed(
            identifier, show: { [self] picture, taken in observer?.cameraSees(picture, taken: taken) }, lose: { [self] in observer?.cameraWasLost() })
        camera.withLock { camera in
            camera?.stop()
            camera = new
        }
    }

    func watch(keys: String, reply: @escaping @Sendable (Bool) -> Void) {
        let shown = ShownKeys(rawValue: keys) ?? .off
        let new = shown == .off ? nil : KeyListener(shown) { [self] stroke in
            if let stroke = try? JSONEncoder().encode(stroke) { observer?.keyWasPressed(stroke) }
        }
        keyboard.withLock { keyboard in
            keyboard?.stop()
            keyboard = new
        }
        reply(shown == .off || new != nil)
    }

    // MARK: The replay

    func startReplay(_ job: Data, reply: @escaping @Sendable (String?) -> Void) {
        Task {
            do {
                guard currentReplay == nil else { throw RecordError.badInput }
                let new = try Replay(JSONDecoder().decode(ReplayJob.self, from: job)) { [self] in observer?.replayEnded($0.rawValue) }
                replay.withLock { $0 = new }
                try await new.start()
                if isOver.withLock({ $0 }) {
                    await new.end()
                    letGo()
                }
                reply(nil)
            } catch {
                reply(Self.reason(for: error))
            }
        }
    }

    func saveReplay(in folder: Data, reply: @escaping @Sendable (Data?, IOSurface?, String?) -> Void) {
        Task {
            await answer(reply) {
                guard let currentReplay else { throw RecordError.empty }
                return try await currentReplay.save(to: URL(sharedFolder: folder).appending(path: "recording.mp4"))
            }
        }
    }

    /// Passes on a movie or the reason there is none.
    private func answer(
        _ reply: @Sendable (Data?, IOSurface?, String?) -> Void, _ make: @Sendable () async throws -> RecordOutcome
    ) async {
        do {
            let outcome = try await make()
            reply(try JSONEncoder().encode(outcome.result), outcome.poster, nil)
        } catch {
            reply(nil, nil, Self.reason(for: error))
        }
    }

    /// What the system says about its errors may have the names of files in it, and the app writes the reason into its log.
    private static func reason(for error: any Error) -> String {
        if let error = error as? RecordError { return String(describing: error) }
        let error = error as NSError
        return "\(error.domain) \(error.code)"
    }

    private var current: Recording? { recording.withLock { $0 } }
    private var currentReplay: Replay? { replay.withLock { $0 } }
}
