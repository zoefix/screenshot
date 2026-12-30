import CoreGraphics
import Foundation
import ImageIO
import IOSurface
import ScreenshotCore
import ScreenshotKit
import UniformTypeIdentifiers

public enum EncoderError: Error, Equatable {
    case badInput, badProfile, failed
    /// The format has no room for an image of this size.
    case tooLarge
    /// The disk is full.
    case noSpace
}

/// Writes image files with the system's encoders, and WebP with our own.
public enum ImageFileWriter {
    /// In pixels. WebP has 14 bits for a side.
    static func longestSide(for format: ImageFormat) -> Int {
        format == .webp ? 16_383 : PixelLimits.longestSide
    }

    public static func write(_ surface: IOSurface, light: IOSurface? = nil, job: EncodeJob) throws -> Data {
        // Without the light it is still the image that most screens show anyway.
        if let light, job.format.holdsLight, let file = try? BrightFileWriter.write(surface, light: light, job: job) { return file }
        return try surface.read { try write($0, job: job) }
    }

    /// The same for pixels that are anywhere else, as long as they stay there meanwhile.
    static func write(_ pixels: PixelImage, job: EncodeJob) throws -> Data {
        guard max(pixels.width, pixels.height) <= longestSide(for: job.format) else { throw EncoderError.tooLarge }
        let space = try colorSpace(of: job)
        if job.format == .webp {
            return try PixelCore.webp(pixels, colorProfile: job.colorProfile, quality: job.quality)
        }
        let alpha: CGImageAlphaInfo = job.format.hasTransparency ? .premultipliedFirst : .noneSkipFirst
        let info = CGBitmapInfo(rawValue: alpha.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        // The last row ends with its last pixel: what follows may not exist.
        let length = pixels.stride * (pixels.height - 1) + pixels.width * 4
        guard let provider = CGDataProvider(
                dataInfo: nil, data: pixels.data, size: length, releaseData: { _, _, _ in }),
              let image = CGImage(
                width: pixels.width, height: pixels.height, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: pixels.stride, space: space, bitmapInfo: info, provider: provider, decode: nil,
                shouldInterpolate: true, intent: .defaultIntent)
        else { throw EncoderError.badInput }
        return try file(of: image, job: job)
    }

    /// Reads a file this app wrote earlier and writes it in another format.
    public static func convert(_ data: Data, job: EncodeJob) throws -> Data {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { throw EncoderError.badInput }
        guard max(image.width, image.height) <= longestSide(for: job.format) else { throw EncoderError.tooLarge }
        var job = job
        if job.pixelsPerPoint <= 0 {
            let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
            job.pixelsPerPoint = ((properties?[kCGImagePropertyDPIWidth] as? Double) ?? 72) / 72
        }
        let isOpaque = [.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo)
        guard job.format == .webp || !(job.format.hasTransparency || isOpaque) else { return try file(of: image, job: job) }

        let space = image.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)!
        guard let context = CGContext(
            data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: space,
            bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue), let bytes = context.data
        else { throw EncoderError.failed }
        let area = CGRect(x: 0, y: 0, width: image.width, height: image.height)
        if !job.format.hasTransparency {
            context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
            context.fill(area)
        }
        context.draw(image, in: area)
        if job.format == .webp {
            let pixels = PixelImage(data: UnsafeRawPointer(bytes), width: context.width, height: context.height, stride: context.bytesPerRow)
            return try PixelCore.webp(pixels, colorProfile: space.copyICCData() as Data?, quality: job.quality)
        }
        guard let flat = context.makeImage() else { throw EncoderError.failed }
        return try file(of: flat, job: job)
    }

    private static func file(of image: CGImage, job: EncodeJob) throws -> Data {
        guard job.format != .pdf else { return try pdf(of: image, pixelsPerPoint: job.pixelsPerPoint) }
        let types: [ImageFormat: UTType] = [.png: .png, .jpeg: .jpeg, .heic: .heic, .avif: UTType("public.avif") ?? .image, .tiff: .tiff]
        guard let type = types[job.format] else { throw EncoderError.badInput }
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(data, type.identifier as CFString, 1, nil) else { throw EncoderError.failed }
        var properties: [CFString: Any] = [:]
        if job.format.hasQuality { properties[kCGImageDestinationLossyCompressionQuality] = min(max(job.quality, 0), 1) }
        if job.pixelsPerPoint > 0 {
            properties[kCGImagePropertyDPIWidth] = 72 * job.pixelsPerPoint
            properties[kCGImagePropertyDPIHeight] = 72 * job.pixelsPerPoint
        }
        if job.format == .tiff { properties[kCGImagePropertyTIFFDictionary] = [kCGImagePropertyTIFFCompression: 5] }
        CGImageDestinationAddImage(destination, image, properties as CFDictionary)
        guard CGImageDestinationFinalize(destination) else {
            // Encoders made for video give up on long images without saying so.
            throw max(image.width, image.height) > 16_384 ? EncoderError.tooLarge : .failed
        }
        return data as Data
    }

    /// One page with exactly the size of the image in points.
    private static func pdf(of image: CGImage, pixelsPerPoint: Double) throws -> Data {
        let scale = pixelsPerPoint > 0 ? pixelsPerPoint : 1
        var page = CGRect(x: 0, y: 0, width: Double(image.width) / scale, height: Double(image.height) / scale)
        let data = NSMutableData()
        guard let consumer = CGDataConsumer(data: data), let context = CGContext(consumer: consumer, mediaBox: &page, nil) else {
            throw EncoderError.failed
        }
        context.beginPDFPage(nil)
        context.draw(image, in: page)
        context.endPDFPage()
        context.closePDF()
        return data as Data
    }

    /// The colors of the image, sRGB if the job does not say. Only a profile for red, green and blue will do.
    static func colorSpace(of job: EncodeJob) throws -> CGColorSpace {
        guard let profile = job.colorProfile else { return CGColorSpace(name: CGColorSpace.sRGB)! }
        guard let space = CGColorSpace(iccData: profile as CFData), space.model == .rgb else { throw EncoderError.badProfile }
        return space
    }
}
