import CoreGraphics
import Export
import Foundation
import IOSurface
import ScreenshotKit

/// What is left of a recording: the movie in its folder and its first picture in small.
struct Recorded {
    var result: RecordResult
    var poster: Bitmap?
}

/// One recording in the recorder service. The service lives exactly as long as this one.
final class RecorderClient {
    var onProgress: ((RecordProgress) -> Void)?
    /// How loud the microphone is, from 0 to 1, before the recording starts.
    var onLevel: ((Double) -> Void)?
    /// It is over although nobody has stopped it here.
    var onEnd: ((RecordEnding, Recorded?) -> Void)?

    private var connection: ServiceConnection<any RecorderProtocol>?

    /// Asks the user when that has not happened yet, and publishes the answer.
    static func requestMicrophone(_ preferences: Preferences) async -> Bool {
        let connection = ServiceConnection<any RecorderProtocol>(AppIdentity.recorderBundleID, (any RecorderProtocol).self)
        defer { connection.close() }
        let isGranted = (try? await connection.call { (service, answer: SingleAnswer<Bool>) in service.requestMicrophone { answer.succeed($0) } }) ?? false
        preferences[Key.microphonePermission] = isGranted ? .granted : .denied
        return isGranted
    }

    /// Reports the level of a microphone until the recording starts.
    func listen(to microphone: String) async {
        try? await connect().call { (service, answer: SingleAnswer<Void>) in
            service.listen(to: microphone)
            answer.succeed(())
        }
    }

    private func connect() -> ServiceConnection<any RecorderProtocol> {
        if let connection { return connection }
        let observer = Observer(
            progress: { [weak self] progress in Task { @MainActor in self?.onProgress?(progress) } },
            level: { [weak self] level in Task { @MainActor in self?.onLevel?(level) } },
            end: { [weak self] ending, result, poster in Task { @MainActor in self?.end(ending, result, poster) } })
        let new = ServiceConnection<any RecorderProtocol>(
            AppIdentity.recorderBundleID, (any RecorderProtocol).self, observer: ((any RecorderObserver).self, observer),
            onLost: { [weak self] in Task { @MainActor in self?.end(.failed, nil, nil) } })
        connection = new
        return new
    }

    func start(_ job: RecordJob) async throws {
        let connection = connect(), description = try JSONEncoder().encode(job)
        do {
            try await connection.call { (service, answer: SingleAnswer<Void>) in
                service.start(description) { reason in
                    if let reason { answer.fail(.encoder(reason)) } else { answer.succeed(()) }
                }
            }
        } catch {
            close()
            // The reasons of the service are plain names.
            if String(describing: error).contains("noPermission") { throw CaptureError.noPermission }
            throw error
        }
    }

    func setPaused(_ isPaused: Bool) async {
        try? await connection?.call { (service, answer: SingleAnswer<Void>) in service.setPaused(isPaused) { answer.succeed(()) } }
    }

    func stop() async throws -> Recorded {
        guard let connection else { throw ExportError.encoder("no recording") }
        defer { close() }
        let answer = try await connection.call { (service, answer: SingleAnswer<Answer>) in
            service.stop { result, poster, reason in
                if let result { answer.succeed(Answer(result: result, poster: poster)) } else { answer.fail(.encoder(reason ?? "no result")) }
            }
        }
        return Recorded(result: try JSONDecoder().decode(RecordResult.self, from: answer.result), poster: Self.bitmap(answer.poster))
    }

    func discard() async {
        try? await connection?.call { (service, answer: SingleAnswer<Void>) in service.discard { answer.succeed(()) } }
        close()
    }

    private struct Answer: Sendable {
        var result: Data
        var poster: IOSurface?
    }

    private func end(_ ending: RecordEnding, _ result: RecordResult?, _ poster: IOSurface?) {
        guard connection != nil else { return }
        close()
        onEnd?(ending, result.map { Recorded(result: $0, poster: Self.bitmap(poster)) })
    }

    func close() {
        connection?.close()
        connection = nil
    }

    private static func bitmap(_ surface: IOSurface?) -> Bitmap? {
        guard let surface, let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        return Bitmap(surface: surface, colorSpace: sRGB)
    }
}

/// What the service calls, on any thread.
private nonisolated final class Observer: NSObject, RecorderObserver, Sendable {
    private let progress: @Sendable (RecordProgress) -> Void
    private let level: @Sendable (Double) -> Void
    private let end: @Sendable (RecordEnding, RecordResult?, IOSurface?) -> Void

    init(
        progress: @escaping @Sendable (RecordProgress) -> Void, level: @escaping @Sendable (Double) -> Void,
        end: @escaping @Sendable (RecordEnding, RecordResult?, IOSurface?) -> Void
    ) {
        self.progress = progress
        self.level = level
        self.end = end
    }

    func recordingProgressed(_ progress: Data) {
        if let progress = try? JSONDecoder().decode(RecordProgress.self, from: progress) { self.progress(progress) }
    }

    func heard(_ level: Double) { self.level(level) }

    func recordingEnded(_ ending: String, result: Data?, poster: IOSurface?) {
        end(RecordEnding(rawValue: ending) ?? .failed, result.flatMap { try? JSONDecoder().decode(RecordResult.self, from: $0) }, poster)
    }
}
