import Foundation
import ScreenshotKit

/// The last seconds of a display in the recorder service. They are gone with this one.
protocol ReplayKeeping: AnyObject {
    /// It is over although nobody has stopped it here.
    var onEnd: ((RecordEnding) -> Void)? { get set }
    func start(_ job: ReplayJob) async throws
    /// Makes a movie of them in the folder of this bookmark, and goes on meanwhile.
    func save(in folder: Data) async throws -> Recorded
    func close()
}

final class ReplayClient: ReplayKeeping {
    var onEnd: ((RecordEnding) -> Void)?

    private var connection: ServiceConnection<any RecorderProtocol>?

    func start(_ job: ReplayJob) async throws {
        let description = try JSONEncoder().encode(job)
        let connection = ServiceConnection.recorder(
            { [weak self] event in
                Task { @MainActor [weak self] in
                    if case .replayEnded(let ending) = event { self?.end(ending) }
                }
            },
            onLost: { [weak self] in Task { @MainActor [weak self] in self?.end(.failed) } })
        self.connection = connection
        try await connection.call { (service, answer: SingleAnswer<Void>) in service.startReplay(description, reply: answer.done) }
    }

    func save(in folder: Data) async throws -> Recorded {
        guard let connection else { throw CaptureError.failed("no replay") }
        return try await connection.movie { $0.saveReplay(in: folder, reply: $1) }
    }

    func close() {
        connection?.close()
        connection = nil
    }

    private func end(_ ending: RecordEnding) {
        guard connection != nil else { return }
        close()
        onEnd?(ending)
    }
}
