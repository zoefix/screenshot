import CoreGraphics
import CoreVideo
import Export
import Foundation
import IOSurface
import ScreenshotKit

/// Opens images from elsewhere. The encoder service decodes them, so that nothing in them can harm the app.
nonisolated enum ImageDecoder {
    private struct Picture: Sendable {
        var surface: IOSurface
        /// An `ImageDescription` as JSON.
        var description: Data
    }

    static func decode(_ data: Data) async throws -> (Bitmap, pixelsPerPoint: Double) {
        let connection = ServiceConnection.encoder()
        defer { connection.close() }
        let picture = try await connection.call { (service: any EncoderProtocol, answer: SingleAnswer<Picture>) in
            service.decode(data) { surface, description, _ in
                if let surface, let description {
                    answer.succeed(Picture(surface: surface, description: description))
                } else {
                    answer.fail(.unreadable)
                }
            }
        }
        // Whatever the image has done to the service must not go any further.
        let surface = picture.surface
        guard let description = try? JSONDecoder().decode(ImageDescription.self, from: picture.description),
              (1...16).contains(description.pixelsPerPoint),
              let space = CGColorSpace(iccData: description.colorProfile as CFData), space.model == .rgb,
              surface.pixelFormat == kCVPixelFormatType_32BGRA, surface.planeCount == 0, surface.width > 0,
              surface.height > 0, surface.bytesPerRow >= surface.width * 4
        else { throw ExportError.unreadable }
        return (Bitmap(surface: surface, colorSpace: space), description.pixelsPerPoint)
    }
}
