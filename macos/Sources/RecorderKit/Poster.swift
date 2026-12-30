import CoreVideo
import Foundation
import IOSurface
import MovieKit

/// The small picture that stands for a movie, BGRA.
enum Poster {
    /// The longer side, in pixels.
    private static let side = 640.0

    static func make(of picture: CVPixelBuffer) -> IOSurface? {
        let width = Double(CVPixelBufferGetWidth(picture)), height = Double(CVPixelBufferGetHeight(picture))
        let factor = min(side / max(width, height, 1), 1)
        guard let scaler = try? PictureScaler(
            width: max(Int(width * factor), 1), height: max(Int(height * factor), 1), pixelFormat: kCVPixelFormatType_32BGRA),
              let copy = try? scaler.scaled(picture), let surface = CVPixelBufferGetIOSurface(copy)?.takeUnretainedValue() else { return nil }
        // Toll-free bridging needs the detour through AnyObject.
        return unsafeDowncast(surface as AnyObject, to: IOSurface.self)
    }
}
