import CoreGraphics
import Foundation
import ImageIO
import IOSurface
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import EncoderKit

@Suite struct ImageFileWriterTests {
    /// Left half red, right half transparent.
    private func surface(_ width: Int = 64, _ height: Int = 40) -> IOSurface {
        let surface = IOSurface(properties: [.width: width, .height: height, .bytesPerElement: 4, .pixelFormat: 0x4247_5241])!
        surface.lock(options: [], seed: nil)
        for y in 0..<height {
            let row = (surface.baseAddress + y * surface.bytesPerRow).assumingMemoryBound(to: UInt32.self)
            for x in 0..<width { row[x] = x < width / 2 ? 0xFFFF_0000 : 0 }
        }
        surface.unlock(options: [], seed: nil)
        return surface
    }

    private func job(_ format: ImageFormat, pixelsPerPoint: Double = 2) -> EncodeJob {
        EncodeJob(format: format, quality: 0.9, pixelsPerPoint: pixelsPerPoint, colorProfile: CGColorSpace(name: CGColorSpace.displayP3)!.copyICCData() as Data?)
    }

    @Test(arguments: [ImageFormat.jpeg, .heic, .avif, .webp, .tiff]) func writesReadableFiles(format: ImageFormat) throws {
        let data = try ImageFileWriter.write(surface(), job: job(format))
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        #expect(image.width == 64 && image.height == 40)
        let hasAlpha = ![.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo)
        #expect(hasAlpha == format.hasTransparency)
    }

    @Test func recordsTheResolution() throws {
        let data = try ImageFileWriter.write(surface(), job: job(.jpeg))
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        #expect(properties?[kCGImagePropertyDPIWidth] as? Double == 144)
    }

    @Test func aPDFPageHasTheSizeInPoints() throws {
        let data = try ImageFileWriter.write(surface(), job: job(.pdf))
        let document = try #require(CGPDFDocument(CGDataProvider(data: data as CFData)!))
        #expect(document.page(at: 1)?.getBoxRect(.mediaBox).size == CGSize(width: 32, height: 20))
    }

    @Test func convertsAFileAndFillsTransparencyForJPEG() throws {
        let png = try ImageFileWriter.write(surface(), job: job(.png))
        let jpeg = try ImageFileWriter.convert(png, job: EncodeJob(format: .jpeg, quality: 1, pixelsPerPoint: 0, colorProfile: nil))
        let source = try #require(CGImageSourceCreateWithData(jpeg as CFData, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        var pixel = [UInt8](repeating: 0, count: 4)
        let context = CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.draw(image, in: CGRect(x: -60, y: -20, width: 64, height: 40))
        #expect(pixel[0] > 245 && pixel[1] > 245 && pixel[2] > 245)
    }

    @Test func anOpaqueFileKeepsItsPixels() throws {
        let page = Pixels(width: 40, height: 30) { x, y in 0xFF00_0000 | UInt32(x * 6) << 16 | UInt32(y * 8) }
        let png = try page.read { try PixelCore.png($0) }
        for (format, tolerance) in [(ImageFormat.tiff, 0), (.jpeg, 24)] {
            let job = EncodeJob(format: format, quality: 1, pixelsPerPoint: 1, colorProfile: nil)
            #expect(try Pixels(file: ImageFileWriter.convert(png, job: job)).difference(to: page) <= tolerance)
        }
    }

    @Test func tellsWhenAFormatHasNoRoom() {
        let column = Pixels(width: 1, height: 16_384) { _, _ in 0xFF12_3456 }
        #expect(throws: EncoderError.tooLarge) { try column.read { try ImageFileWriter.write($0, job: job(.webp)) } }
        let row = Pixels(width: 65_501, height: 1) { _, _ in 0xFF12_3456 }
        #expect(throws: EncoderError.tooLarge) { try row.read { try ImageFileWriter.write($0, job: job(.jpeg)) } }
    }

    @Test func readsOnlyOrdinaryPixels() {
        let planes = IOSurface(properties: [.width: 64, .height: 40, .bytesPerElement: 2, .pixelFormat: 0x7975_7673])!
        #expect(throws: EncoderError.badInput) { try ImageFileWriter.write(planes, job: job(.jpeg)) }
    }

    @Test func refusesRubbish() {
        #expect(throws: EncoderError.badInput) { try ImageFileWriter.convert(Data("not an image".utf8), job: job(.jpeg)) }
        #expect(throws: EncoderError.badProfile) {
            try ImageFileWriter.write(surface(), job: EncodeJob(format: .jpeg, quality: 1, pixelsPerPoint: 1, colorProfile: Data([1, 2, 3])))
        }
    }
}
