import CoreGraphics
import Export
import Foundation
import IOSurface
import ScreenshotKit

/// What the recorder service tells without being asked.
nonisolated enum RecorderEvent: Sendable {
    case progress(RecordProgress)
    case ended(RecordEnding, RecordResult?, IOSurface?)
    /// What the camera sees. The next picture comes once `taken` was called.
    case picture(IOSurface, taken: @Sendable () -> Void)
    case cameraLost
    case key(KeyStroke)
    case replayEnded(RecordEnding)
}

/// What the service calls, on any thread.
nonisolated final class RecorderEvents: NSObject, RecorderObserver, Sendable {
    private let handle: @Sendable (RecorderEvent) -> Void

    init(_ handle: @escaping @Sendable (RecorderEvent) -> Void) { self.handle = handle }

    func recordingProgressed(_ progress: Data) {
        if let progress = try? JSONDecoder().decode(RecordProgress.self, from: progress) { handle(.progress(progress)) }
    }

    func recordingEnded(_ ending: String, result: Data?, poster: IOSurface?) {
        handle(.ended(RecordEnding(rawValue: ending) ?? .failed, result.flatMap { try? JSONDecoder().decode(RecordResult.self, from: $0) }, poster))
    }

    func cameraSees(_ picture: IOSurface, taken: @escaping @Sendable () -> Void) { handle(.picture(picture, taken: taken)) }

    func cameraWasLost() { handle(.cameraLost) }

    func keyWasPressed(_ stroke: Data) {
        if let stroke = try? JSONDecoder().decode(KeyStroke.self, from: stroke) { handle(.key(stroke)) }
    }

    func replayEnded(_ ending: String) { handle(.replayEnded(RecordEnding(rawValue: ending) ?? .failed)) }
}

nonisolated extension ServiceConnection where Service == any RecorderProtocol {
    /// `handle` gets everything the service tells, on any thread. `onLost` is called when the service is gone all of a sudden.
    static func recorder(_ handle: (@Sendable (RecorderEvent) -> Void)? = nil, onLost: (@Sendable () -> Void)? = nil) -> ServiceConnection {
        var observer: (Protocol, NSObject)?
        if let handle { observer = ((any RecorderObserver).self, RecorderEvents(handle)) }
        return ServiceConnection(
            AppIdentity.recorderBundleID, (any RecorderProtocol).self, observer: observer, ping: { $0.ping(reply: $1) }, onLost: onLost)
    }

    /// Sends something that has no answer.
    func tell(isolation: isolated (any Actor)? = #isolation, _ message: (Service) -> Void) async {
        _ = try? await call(isolation: isolation) { (service: Service, answer: SingleAnswer<Void>) in
            message(service)
            answer.succeed(())
        }
    }

    /// Asks for a movie. The answer has it in the folder that the service was given, or the reason there is none.
    func movie(
        isolation: isolated (any Actor)? = #isolation, _ request: (Service, @escaping @Sendable (Data?, IOSurface?, String?) -> Void) -> Void
    ) async throws -> Recorded {
        try await call(isolation: isolation) { (service: Service, answer: SingleAnswer<Recorded>) in
            request(service) { result, poster, reason in
                guard let result = result.flatMap({ try? JSONDecoder().decode(RecordResult.self, from: $0) }) else {
                    return answer.fail(.encoder(reason ?? "no result"))
                }
                answer.succeed(Recorded(result, surface: poster))
            }
        }
    }
}

nonisolated extension SingleAnswer where Answer == Void {
    /// For requests that are answered with nothing or with the reason it was not possible.
    var done: @Sendable (String?) -> Void {
        { reason in
            if let reason { self.fail(.encoder(reason)) } else { self.succeed(()) }
        }
    }
}

/// What is left of a recording: the movie in its folder and a picture of it in small.
nonisolated struct Recorded: Sendable {
    var result: RecordResult
    var poster: Bitmap?
}

nonisolated extension Recorded {
    init(_ result: RecordResult, surface: IOSurface?) {
        let space = CGColorSpace(name: CGColorSpace.sRGB)
        self.init(result: result, poster: surface.flatMap { surface in space.map { Bitmap(surface: surface, colorSpace: $0) } })
    }
}
