import CoreGraphics
import Export
import Foundation
import ScreenshotKit

/// One recording in the recorder service, from getting ready for it to the finished movie.
final class RecorderClient {
    /// Before the recording begins it only says how loud the sounds are.
    var onProgress: ((RecordProgress) -> Void)?
    /// It is over although nobody has stopped it here.
    var onEnd: ((RecordEnding, Recorded?) -> Void)?
    /// The service cannot get ready. Beginning tries it once more.
    var onFailure: ((any Error) -> Void)?

    private var connection: ServiceConnection<any RecorderProtocol>?
    /// What the service has to be ready for, and what it is ready for.
    private var wanted: RecordJob?
    private var ready: RecordJob?
    private var preparation: Task<Void, any Error>?
    private var isRunning = false
    private var isClosed = false

    /// How long it may take to get ready or to begin, in seconds. On a slow Mac it is three, but the system may have to ask the user something.
    private static let patience = 30.0

    /// The process that records, once it does.
    var process: pid_t? { connection?.process }

    /// Lets the service do everything that takes time, about a second altogether, so that the movie can begin in the very
    /// moment somebody asks for it. Nothing is written yet. When this is called again with something else, only that counts.
    func prepare(_ job: RecordJob) {
        guard !isClosed, !isRunning else { return }
        wanted = job
        guard preparation == nil else { return }
        preparation = Task {
            defer { preparation = nil }
            do {
                while !isClosed, let job = wanted, job != ready {
                    guard !job.isServed(by: ready) else {
                        await tellWindows()
                        continue
                    }
                    ready = nil
                    let description = try JSONEncoder().encode(job)
                    try await connect().call(within: Self.patience) { (service, answer: SingleAnswer<Void>) in
                        service.prepare(description, reply: answer.done)
                    }
                    ready = job
                }
            } catch {
                let error = Self.meaning(of: error)
                if !isClosed { onFailure?(error) }
                throw error
            }
        }
    }

    /// The movie begins with what is on the screen now. Returns when its first picture is written.
    func start(_ job: RecordJob) async throws {
        do {
            do {
                try await begin(job)
            } catch ExportError.serviceHangs where ready != nil {
                // Another one will probably do.
                connection?.close()
                (connection, ready) = (nil, nil)
                try await begin(job)
            }
            isRunning = true
        } catch {
            close()
            throw Self.meaning(of: error)
        }
    }

    private func begin(_ job: RecordJob) async throws {
        if !job.isServed(by: ready) || preparation != nil {
            onFailure = nil
            prepare(job)
            try await preparation?.value
        }
        try await connect().call(within: Self.patience) { (service, answer: SingleAnswer<Void>) in service.start(reply: answer.done) }
    }

    /// The windows of this app that belong into the movie from now on. They may come and go at any time.
    func show(windows: [CGWindowID]) {
        wanted?.shownWindows = windows
        if preparation == nil { Task { await tellWindows() } }
    }

    private func tellWindows() async {
        guard let windows = wanted?.shownWindows, let ready, ready.shownWindows != windows else { return }
        self.ready?.shownWindows = windows
        if let list = try? JSONEncoder().encode(windows) { await connection?.tell { $0.show(windows: list) } }
    }

    /// Silence takes the place of these sounds.
    func mute(_ sounds: Set<RecordResult.Sound>) {
        guard let list = try? JSONEncoder().encode(sounds) else { return }
        Task { await connection?.tell { $0.mute(list) } }
    }

    func setPaused(_ isPaused: Bool) async {
        try? await connection?.call { (service, answer: SingleAnswer<Void>) in service.setPaused(isPaused) { answer.succeed(()) } }
    }

    func stop() async throws -> Recorded {
        guard let connection else { throw ExportError.encoder("no recording") }
        defer { close() }
        return try await connection.movie { $0.stop(reply: $1) }
    }

    func discard() async {
        try? await connection?.call { (service, answer: SingleAnswer<Void>) in service.discard { answer.succeed(()) } }
        close()
    }

    /// The service lets go of whatever it has got ready. There is no way back.
    func close() {
        isClosed = true
        connection?.close()
        connection = nil
        (wanted, ready) = (nil, nil)
    }

    private func connect() throws -> ServiceConnection<any RecorderProtocol> {
        if let connection { return connection }
        guard !isClosed else { throw ExportError.encoder("closed") }
        let new = ServiceConnection.recorder(
            { [weak self] event in Task { @MainActor [weak self] in self?.receive(event) } },
            onLost: { [weak self] in Task { @MainActor [weak self] in self?.end(.failed, nil) } })
        connection = new
        return new
    }

    private func receive(_ event: RecorderEvent) {
        switch event {
        case .progress(let progress): onProgress?(progress)
        case .ended(let ending, let result, let poster): end(ending, result.map { Recorded($0, surface: poster) })
        case .picture, .cameraLost, .key, .replayEnded: break
        }
    }

    private func end(_ ending: RecordEnding, _ recorded: Recorded?) {
        guard !isClosed else { return }
        // Nothing has been recorded yet. The next one who asks for something gets everything ready again.
        guard isRunning else { return ready = nil }
        close()
        onEnd?(ending, recorded)
    }

    /// The reasons of the service are plain names.
    private static func meaning(of error: any Error) -> any Error {
        String(describing: error).contains("noPermission") ? CaptureError.noPermission : error
    }
}

private extension RecordJob {
    /// Whether what is ready for the other one will do for this one. Windows may come and go without anything else changing.
    func isServed(by other: RecordJob?) -> Bool {
        guard var other else { return false }
        other.shownWindows = shownWindows
        return self == other
    }
}
