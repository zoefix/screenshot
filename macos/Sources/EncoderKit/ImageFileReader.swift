import CoreGraphics
import Foundation
import ImageIO
import ScreenshotKit

/// Decodes images from elsewhere. Whatever a file does to the system's decoders, it does to this process only.
enum ImageFileReader {
    /// Larger files are no images that anybody wants to look at.
    private static let longestFile = 1 << 29

    static func read(_ data: Data) throws -> (Bitmap, ImageDescription) {
        let options: [CFString: Any] = [kCGImageSourceShouldCache: false]
        guard data.count <= longestFile,
              let source = CGImageSourceCreateWithData(data as CFData, options as CFDictionary),
              CGImageSourceGetCount(source) > 0
        else { throw EncoderError.badInput }
        let index = CGImageSourceGetPrimaryImageIndex(source)
        // The size is known before anything is decoded.
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? Int,
              let height = properties[kCGImagePropertyPixelHeight] as? Int
        else { throw EncoderError.badInput }
        guard PixelLimits.allow(width: width, height: height) else { throw EncoderError.tooLarge }
        guard let image = CGImageSourceCreateImageAtIndex(source, index, options as CFDictionary),
              PixelLimits.allow(width: image.width, height: image.height)
        else { throw EncoderError.badInput }

        let orientation = (properties[kCGImagePropertyOrientation] as? UInt32)
            .flatMap(CGImagePropertyOrientation.init(rawValue:))
        let (picture, profile) = try draw(image, orientation: orientation ?? .up)
        return (picture, ImageDescription(pixelsPerPoint: pixelsPerPoint(properties), colorProfile: profile))
    }

    /// In the image's own colors, if they are red, green and blue.
    private static func draw(_ image: CGImage, orientation: CGImagePropertyOrientation) throws -> (Bitmap, Data) {
        let width = Double(image.width), height = Double(image.height)
        let size = orientation.isOnItsSide ? (image.height, image.width) : (image.width, image.height)
        let own = image.colorSpace.flatMap { $0.model == .rgb && $0.supportsOutput ? $0 : nil }
        for space in [own, CGColorSpace(name: CGColorSpace.sRGB)].compactMap({ $0 }) {
            guard let profile = space.copyICCData() as Data?,
                  let picture = Bitmap(width: size.0, height: size.1, colorSpace: space) else { continue }
            let isDrawn = picture.write { bytes, stride in
                guard let context = CGContext(
                    data: bytes, width: size.0, height: size.1, bitsPerComponent: 8, bytesPerRow: stride, space: space,
                    bitmapInfo: Bitmap.info.rawValue) else { return false }
                context.setBlendMode(.copy)
                context.interpolationQuality = .none
                context.concatenate(orientation.transform(width: width, height: height))
                context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
                context.flush()
                return true
            }
            if isDrawn { return (picture, profile) }
        }
        throw EncoderError.failed
    }

    /// 72 dots per inch are one pixel per point. Only whole multiples stand for a sharp display; anything else, such as
    /// the 300 of a photo, is about paper.
    private static func pixelsPerPoint(_ properties: [CFString: Any]) -> Double {
        guard let across = properties[kCGImagePropertyDPIWidth] as? Double,
              let down = properties[kCGImagePropertyDPIHeight] as? Double, abs(across - down) < 1
        else { return 1 }
        let scale = (across / 72).rounded()
        return (2...4).contains(scale) && abs(across / 72 - scale) < 0.01 ? scale : 1
    }
}

extension CGImagePropertyOrientation {
    /// Whether rows and columns change places.
    var isOnItsSide: Bool {
        switch self {
        case .up, .upMirrored, .down, .downMirrored: false
        case .leftMirrored, .right, .rightMirrored, .left: true
        }
    }

    /// Brings an image of this size, drawn at the origin, into the position it should be seen in. y grows up.
    func transform(width: Double, height: Double) -> CGAffineTransform {
        switch self {
        case .up: .identity
        case .upMirrored: CGAffineTransform(a: -1, b: 0, c: 0, d: 1, tx: width, ty: 0)
        case .down: CGAffineTransform(a: -1, b: 0, c: 0, d: -1, tx: width, ty: height)
        case .downMirrored: CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 0, ty: height)
        case .leftMirrored: CGAffineTransform(a: 0, b: -1, c: -1, d: 0, tx: height, ty: width)
        case .right: CGAffineTransform(a: 0, b: -1, c: 1, d: 0, tx: 0, ty: width)
        case .rightMirrored: CGAffineTransform(a: 0, b: 1, c: 1, d: 0, tx: 0, ty: 0)
        case .left: CGAffineTransform(a: 0, b: 1, c: -1, d: 0, tx: height, ty: 0)
        }
    }
}
