import CoreGraphics
import Foundation
import ImageIO
import IOSurface
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import EncoderKit

@Suite struct BrightFileWriterTests {
    /// The bright picture has two halves of 100 by 60 pixels, white and four times as bright as white, and lies in the middle of a grey image
    /// with 20 pixels around it, which shows both as white.
    private struct Sample {
        let image: IOSurface
        let light: IOSurface
        var job: EncodeJob

        init(_ format: ImageFormat, isReduced: Bool = false, isOpen: Bool = false) throws {
            let step = isReduced ? 2 : 1, width = 200 / step, height = 60 / step
            let image = try #require(IOSurface(properties: [
                .width: width + 40, .height: height + 40, .bytesPerElement: 4, .pixelFormat: 0x4247_5241,
            ]))
            image.lock(options: [], seed: nil)
            for y in 0..<image.height {
                let row = (image.baseAddress + y * image.bytesPerRow).assumingMemoryBound(to: UInt32.self)
                for x in 0..<image.width {
                    let isInside = (20..<20 + width).contains(x) && (20..<20 + height).contains(y)
                    row[x] = isInside ? 0xFFFF_FFFF : isOpen ? 0 : 0xFF80_8080
                }
            }
            image.unlock(options: [], seed: nil)
            self.image = image

            let space = try #require(CGColorSpace(name: CGColorSpace.extendedLinearSRGB))
            let info = CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.floatComponents.rawValue | CGBitmapInfo.byteOrder16Little.rawValue
            let context = try #require(CGContext(
                data: nil, width: 200, height: 60, bitsPerComponent: 16, bytesPerRow: 0, space: space, bitmapInfo: info))
            for (index, value) in [1.0, 4].enumerated() {
                context.setFillColor(try #require(CGColor(colorSpace: space, components: [value, value, value, 1])))
                context.fill(CGRect(x: index * 100, y: 0, width: 100, height: 60))
            }
            let screen = try #require(context.makeImage())
            light = try #require(BrightPicture(screen, region: PixelRect(x: 0, y: 0, width: 200, height: 60))).surface
            job = EncodeJob(
                format: format, quality: 0.95, pixelsPerPoint: 2, colorProfile: CGColorSpace(name: CGColorSpace.sRGB)!.copyICCData() as Data?,
                lightPlace: CGRect(x: 20, y: 20, width: width, height: height))
        }

        /// Nil where the system has nothing to write such a file with, as in some virtual machines.
        func file() throws -> Data? {
            do { return try BrightFileWriter.write(image, light: light, job: job) } catch where Machine.isVirtual { return nil }
        }
    }

    /// Linear light at a place that counts from the top, 1 is white.
    private func brightness(_ file: Data, _ x: Int, _ y: Int, isBright: Bool) throws -> Double {
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        let request = isBright ? kCGImageSourceDecodeToHDR : kCGImageSourceDecodeToSDR
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceDecodeRequest: request] as CFDictionary))
        let space = try #require(CGColorSpace(name: CGColorSpace.extendedLinearSRGB))
        let info = CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.floatComponents.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
        let context = try #require(CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 32, bytesPerRow: 16, space: space, bitmapInfo: info))
        context.draw(image, in: CGRect(x: -x, y: y + 1 - image.height, width: image.width, height: image.height))
        return Double(try #require(context.data).load(fromByteOffset: 4, as: Float.self))
    }

    private func hasLight(_ file: Data) throws -> Bool {
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        return CGImageSourceCopyAuxiliaryDataInfoAtIndex(source, 0, kCGImageAuxiliaryDataTypeISOGainMap) != nil
    }

    @Test(arguments: [ImageFormat.heic, .jpeg], [false, true]) func shinesOnlyWhereTheScreenDid(format: ImageFormat, isReduced: Bool) throws {
        let sample = try Sample(format, isReduced: isReduced)
        guard let file = try sample.file() else { return }
        let step = isReduced ? 2 : 1, white = 20 + 50 / step, bright = 20 + 150 / step, middle = 20 + 30 / step
        #expect(try hasLight(file))
        for x in [white, bright] { #expect(try abs(brightness(file, x, middle, isBright: false) - 1) < 0.05) }
        #expect(try abs(brightness(file, white, middle, isBright: true) - 1) < 0.08)
        #expect(try abs(brightness(file, bright, middle, isBright: true) - 4) < 0.3)
        // The grey around it.
        for isBright in [false, true] { #expect(try abs(brightness(file, bright, 8, isBright: isBright) - 0.216) < 0.03) }
    }

    @Test func keepsTheResolutionAndWhatCanBeSeenThrough() throws {
        guard let file = try Sample(.heic, isOpen: true).file() else { return }
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        #expect(properties?[kCGImagePropertyDPIWidth] as? Double == 144)
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        #expect(![.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo))
        #expect(try brightness(file, 100, 5, isBright: false) < 0.01)
    }

    /// Better an ordinary image than none.
    @Test func whatMakesNoSenseIsLeftOut() throws {
        var sample = try Sample(.heic)
        for place in [nil, CGRect(x: 100, y: 0, width: 200, height: 60), CGRect(x: 0, y: 0, width: 0, height: 60)] {
            sample.job.lightPlace = place
            #expect(throws: EncoderError.self) { try BrightFileWriter.write(sample.image, light: sample.light, job: sample.job) }
            #expect(try !hasLight(ImageFileWriter.write(sample.image, light: sample.light, job: sample.job)))
        }
        sample.job.lightPlace = CGRect(x: 20, y: 20, width: 200, height: 60)
        #expect(throws: EncoderError.self) { try BrightFileWriter.write(sample.image, light: sample.image, job: sample.job) }
        sample.job.format = .png
        #expect(throws: EncoderError.self) { try BrightFileWriter.write(sample.image, light: sample.light, job: sample.job) }
    }
}
