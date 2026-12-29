import CoreGraphics
import Foundation
import ImageIO
import IOSurface
import ScreenshotCore
import ScreenshotKit
import UniformTypeIdentifiers

public enum EncoderError: Error, Equatable {
    case badInput, badProfile, failed
}

/// Writes image files with the system's encoders, and WebP with our own.
public enum ImageFileWriter {
    /// Far beyond any screen, and small enough that sizes cannot overflow.
    private static let largestSide = 65_500

    public static func write(_ surface: IOSurface, job: EncodeJob) throws -> Data {
        guard (1...largestSide).contains(surface.width), (1...largestSide).contains(surface.height), surface.bytesPerElement == 4,
              surface.bytesPerRow >= surface.width * 4 else { throw EncoderError.badInput }
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }

        if job.format == .webp {
            let image = PixelImage(data: UnsafeRawPointer(surface.baseAddress), width: surface.width, height: surface.height, stride: surface.bytesPerRow)
            return try PixelCore.webp(image, colorProfile: job.colorProfile, quality: job.quality)
        }
        let info = CGBitmapInfo(rawValue: (job.format.hasTransparency ? CGImageAlphaInfo.premultipliedFirst : .noneSkipFirst).rawValue
            | CGBitmapInfo.byteOrder32Little.rawValue)
        guard let provider = CGDataProvider(
                dataInfo: nil, data: surface.baseAddress, size: surface.bytesPerRow * surface.height, releaseData: { _, _, _ in }),
              let image = CGImage(
                width: surface.width, height: surface.height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: surface.bytesPerRow,
                space: try colorSpace(of: job), bitmapInfo: info, provider: provider, decode: nil, shouldInterpolate: true,
                intent: .defaultIntent)
        else { throw EncoderError.badInput }
        return try file(of: image, job: job)
    }

    /// Reads a file this app wrote earlier and writes it in another format.
    public static func convert(_ data: Data, job: EncodeJob) throws -> Data {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil), image.width <= largestSide, image.height <= largestSide
        else { throw EncoderError.badInput }
        var job = job
        if job.pixelsPerPoint <= 0 {
            let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
            job.pixelsPerPoint = ((properties?[kCGImagePropertyDPIWidth] as? Double) ?? 72) / 72
        }
        guard job.format == .webp || !job.format.hasTransparency else { return try file(of: image, job: job) }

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
        guard CGImageDestinationFinalize(destination) else { throw EncoderError.failed }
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

    private static func colorSpace(of job: EncodeJob) throws -> CGColorSpace {
        guard let profile = job.colorProfile else { return CGColorSpace(name: CGColorSpace.sRGB)! }
        guard let space = CGColorSpace(iccData: profile as CFData), space.model == .rgb else { throw EncoderError.badProfile }
        return space
    }
}
