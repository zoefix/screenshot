import CoreVideo
import Foundation
import IOSurface
import ScreenshotCore
import ScreenshotKit

/// What another process has asked for, after a look at every value that could do harm.
struct CheckedJob: Sendable {
    /// Beyond any long capture.
    private static let longestSide = 65_500
    private static let mostPixels: CGFloat = 200_000_000
    private static let mostLanguages = 20
    /// The longest language tag that BCP 47 tells programs to expect.
    private static let longestLanguage = 35

    let surface: IOSurface
    /// Whole pixels inside of the surface.
    let region: PixelRect
    /// Pixels per point.
    let scale: Double
    let languages: [String]

    init(_ job: ReadJob, of surface: IOSurface) throws {
        let sides = 1...Self.longestSide
        guard surface.pixelFormat == kCVPixelFormatType_32BGRA, surface.planeCount == 0, surface.bytesPerElement == 4,
              sides.contains(surface.width), sides.contains(surface.height), surface.bytesPerRow >= surface.width * 4,
              surface.allocationSize >= surface.bytesPerRow * (surface.height - 1) + surface.width * 4
        else { throw ReaderError.badInput }

        let left = job.region.minX.rounded(), right = job.region.maxX.rounded()
        let top = job.region.minY.rounded(), bottom = job.region.maxY.rounded()
        // None of these is true for something that is no number.
        guard left >= 0, top >= 0, right > left, bottom > top, right <= CGFloat(surface.width),
              bottom <= CGFloat(surface.height), (right - left) * (bottom - top) <= Self.mostPixels,
              (0.5...8).contains(job.scale)
        else { throw ReaderError.badInput }

        guard job.languages.count <= Self.mostLanguages, job.languages.allSatisfy(Self.isLanguage) else {
            throw ReaderError.badInput
        }
        self.surface = surface
        region = PixelRect(x: Int(left), y: Int(top), width: Int(right - left), height: Int(bottom - top))
        scale = job.scale
        languages = job.languages
    }

    private static func isLanguage(_ tag: String) -> Bool {
        (1...longestLanguage).contains(tag.utf8.count) && tag.utf8.allSatisfy(isTagLetter)
    }

    private static func isTagLetter(_ letter: UInt8) -> Bool {
        switch letter {
        case UInt8(ascii: "a")...UInt8(ascii: "z"), UInt8(ascii: "A")...UInt8(ascii: "Z"),
             UInt8(ascii: "0")...UInt8(ascii: "9"), UInt8(ascii: "-"), UInt8(ascii: "_"):
            true
        default:
            false
        }
    }
}
