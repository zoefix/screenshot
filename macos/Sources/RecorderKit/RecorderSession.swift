import AVFoundation
import IOSurface
import ScreenshotKit
import Synchronization

/// What one connection asks for: a single recording.
final class RecorderSession: NSObject, RecorderProtocol, Sendable {
    private let recording = Mutex<Recording?>(nil)
    private let listener = Mutex<MicrophoneListener?>(nil)
    /// Proxies may be called from any thread.
    private nonisolated(unsafe) let observer: (any RecorderObserver)?

    init(observer: (any RecorderObserver)?) { self.observer = observer }

    func requestMicrophone(reply: @escaping @Sendable (Bool) -> Void) {
        AVCaptureDevice.requestAccess(for: .audio, completionHandler: reply)
    }

    func listen(to microphone: String) {
        let new = MicrophoneListener(microphone) { [self] level in observer?.heard(level) }
        listener.withLock { listener in
            listener?.stop()
            listener = new
        }
    }

    func start(_ job: Data, reply: @escaping @Sendable (String?) -> Void) {
        stopListening()
        Task {
            do {
                try await start(JSONDecoder().decode(RecordJob.self, from: job))
                reply(nil)
            } catch {
                reply(String(describing: error))
            }
        }
    }

    private func start(_ job: RecordJob) async throws {
        var isStale = false
        guard let folder = try? URL(resolvingBookmarkData: job.folder, options: .withoutUI, bookmarkDataIsStale: &isStale) else { throw RecordError.badInput }
        let new = try Recording(
            job, in: folder,
            report: { [self] progress in
                if let progress = try? JSONEncoder().encode(progress) { observer?.recordingProgressed(progress) }
            },
            ended: { [self] ending, outcome in
                observer?.recordingEnded(ending.rawValue, result: outcome.flatMap { try? JSONEncoder().encode($0.result) }, poster: outcome?.poster)
            })
        try recording.withLock { recording in
            guard recording == nil else { throw RecordError.badInput }
            recording = new
        }
        try await new.start()
    }

    func setPaused(_ isPaused: Bool, reply: @escaping @Sendable () -> Void) {
        Task {
            await current?.setPaused(isPaused)
            reply()
        }
    }

    func stop(reply: @escaping @Sendable (Data?, IOSurface?, String?) -> Void) {
        Task {
            do {
                guard let current else { throw RecordError.empty }
                let outcome = try await current.stop()
                reply(try JSONEncoder().encode(outcome.result), outcome.poster, nil)
            } catch {
                reply(nil, nil, String(describing: error))
            }
        }
    }

    func discard(reply: @escaping @Sendable () -> Void) {
        Task {
            await current?.discard()
            reply()
        }
    }

    /// Finishes the movie if that has not happened yet.
    func end() async {
        stopListening()
        _ = try? await current?.stop()
    }

    private func stopListening() {
        listener.withLock { listener in
            listener?.stop()
            listener = nil
        }
    }

    private var current: Recording? { recording.withLock { $0 } }
}
