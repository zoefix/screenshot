import CoreGraphics
import Export
import Foundation
import IOSurface
import ScreenshotKit

/// One long capture in the encoder service. It has a connection of its own, and all of it vanishes with that.
final class StitchClient {
    private let connection = ServiceConnection.encoder()
    /// The same for all pictures.
    private var colorSpace: CGColorSpace?

    init(job: StitchJob) async throws {
        let description = try JSONEncoder().encode(job)
        try await connection.call { (service: any EncoderProtocol, answer: SingleAnswer<Void>) in
            service.beginStitching(description) { reason in
                if let reason { answer.fail(.encoder(reason)) } else { answer.succeed(()) }
            }
        }
    }

    /// Nobody may change the bitmap before this returns.
    func add(_ bitmap: Bitmap) async throws -> StitchProgress {
        colorSpace = bitmap.colorSpace
        let progress: Data = try await connection.call { $0.addToStitching(bitmap.surface, reply: $1.reply) }
        return try JSONDecoder().decode(StitchProgress.self, from: progress)
    }

    /// Everything so far in small, no larger than `size` in pixels.
    func preview(size: CGSize) async -> Bitmap? {
        guard let colorSpace else { return nil }
        let surface = try? await connection.call { (service: any EncoderProtocol, answer: SingleAnswer<IOSurface>) in
            service.previewStitching(size: size) { surface in
                if let surface { answer.succeed(surface) } else { answer.fail(.encoder("no preview")) }
            }
        }
        // The service does not know the colors. A copy has them, so that a layer shows the right ones.
        return surface.flatMap { Bitmap(surface: $0, colorSpace: colorSpace).copy() }
    }

    /// The finished file. May be asked for more than once, each time in another way, but after the first time no more
    /// pictures can be added.
    func finish(_ export: StitchExport, backdrop: Bitmap?) async throws -> Data {
        let description = try JSONEncoder().encode(export)
        return try await connection.call {
            $0.finishStitching(description, backdrop: backdrop?.surface, reply: $1.reply)
        }
    }

    /// Ends the capture and deletes everything about it. Whoever still waits for an answer gets an error.
    func cancel() { connection.close() }
}
