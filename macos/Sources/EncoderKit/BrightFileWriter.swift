import CoreGraphics
import CoreImage
import Foundation
import ImageIO
import IOSurface
import ScreenshotKit

/// Writes an image that looks as ever on most screens and shines on those that can show more than white: beside the usual picture, the file
/// says how much brighter each place is (ISO 21496-1).
enum BrightFileWriter {
    /// Screens do not get any brighter than this, in multiples of white.
    private static let brightest = 16.0

    static func write(_ surface: IOSurface, light: IOSurface, job: EncodeJob) throws -> Data {
        let area = CGRect(x: 0, y: 0, width: surface.width, height: surface.height)
        guard job.format.holdsLight, let place = job.lightPlace, place.width >= 1, place.height >= 1, area.contains(place),
              light.pixelFormat == BrightPicture.pixelFormat, max(surface.width, surface.height) <= ImageFileWriter.longestSide(for: job.format),
              let extended = CGColorSpace(name: BrightPicture.colorSpaceName), let linear = CGColorSpace(name: CGColorSpace.extendedLinearSRGB)
        else { throw EncoderError.badInput }
        let space = try ImageFileWriter.colorSpace(of: job)
        let usual = image(of: surface, space).settingProperties(properties(of: job))
        // The place counts from the top, and Core Image from the bottom. The usual picture may be smaller than the one of the screen.
        let gain = image(of: light, extended)
            .transformed(by: CGAffineTransform(scaleX: place.width / CGFloat(light.width), y: place.height / CGFloat(light.height)))
            .transformed(by: CGAffineTransform(translationX: place.minX, y: area.height - place.maxY))
            .applyingFilter("CIColorClamp", parameters: [
                "inputMinComponents": CIVector(x: 1, y: 1, z: 1, w: 1),
                "inputMaxComponents": CIVector(x: brightest, y: brightest, z: brightest, w: 1),
            ])
            .composited(over: CIImage(color: .white))
            .cropped(to: area)
        let shining = usual.applyingFilter("CIMultiplyCompositing", parameters: [kCIInputBackgroundImageKey: gain])
        let context = CIContext(options: [.workingColorSpace: linear, .workingFormat: CIFormat.RGBAh, .cacheIntermediates: false])
        let options: [CIImageRepresentationOption: Any] = [
            .hdrImage: shining, CIImageRepresentationOption(rawValue: kCGImageDestinationLossyCompressionQuality as String): min(max(job.quality, 0), 1),
        ]
        let data = job.format == .jpeg
            ? context.jpegRepresentation(of: usual, colorSpace: space, options: options)
            : context.heifRepresentation(of: usual, format: .RGBA8, colorSpace: space, options: options)
        guard let data else { throw EncoderError.failed }
        return data
    }

    private static func image(of surface: IOSurface, _ space: CGColorSpace) -> CIImage {
        CIImage(ioSurface: unsafeBitCast(surface, to: IOSurfaceRef.self), options: [.colorSpace: space])
    }

    private static func properties(of job: EncodeJob) -> [String: Any] {
        guard job.pixelsPerPoint > 0 else { return [:] }
        return [kCGImagePropertyDPIWidth as String: 72 * job.pixelsPerPoint, kCGImagePropertyDPIHeight as String: 72 * job.pixelsPerPoint]
    }
}
