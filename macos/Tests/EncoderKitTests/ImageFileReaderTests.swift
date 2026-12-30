import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
import UniformTypeIdentifiers
@testable import EncoderKit

@Suite struct ImageFileReaderTests {
    /// Four by three pixels, all of them different.
    private let picture = Pixels(width: 4, height: 3) { x, y in
        0xFF00_0020 | UInt32(x * 60) << 16 | UInt32(y * 100) << 8
    }

    private func image(_ pixels: Pixels, _ space: CGColorSpace = sRGB) throws -> CGImage {
        let data = pixels.values.withUnsafeBytes { Data($0) }
        let provider = try #require(CGDataProvider(data: data as CFData))
        return try #require(CGImage(
            width: pixels.width, height: pixels.height, bitsPerComponent: 8, bitsPerPixel: 32,
            bytesPerRow: pixels.width * 4, space: space, bitmapInfo: Bitmap.info, provider: provider, decode: nil,
            shouldInterpolate: false, intent: .defaultIntent))
    }

    private func file(_ image: CGImage, _ properties: [CFString: Any] = [:]) throws -> Data {
        let data = NSMutableData(), type = UTType.tiff.identifier as CFString
        let destination = try #require(CGImageDestinationCreateWithData(data, type, 1, nil))
        CGImageDestinationAddImage(destination, image, properties as CFDictionary)
        try #require(CGImageDestinationFinalize(destination))
        return data as Data
    }

    private func decoded(_ data: Data) throws -> (pixels: Pixels, description: ImageDescription) {
        let (bitmap, description) = try ImageFileReader.read(data)
        return (bitmap.read { Pixels($0) }, description)
    }

    /// What the brightest red of a color space is in sRGB, whose own is 1, 0, 0.
    private func red(of space: CGColorSpace) throws -> [CGFloat] {
        let color = try #require(CGColor(colorSpace: space, components: [1, 0, 0, 1]))
        let extended = try #require(CGColorSpace(name: CGColorSpace.extendedSRGB))
        let converted = color.converted(to: extended, intent: .relativeColorimetric, options: nil)
        return try #require(converted?.components)
    }

    @Test func keepsPixelsAndColors() throws {
        for space in [sRGB, displayP3] {
            let (pixels, description) = try decoded(file(image(picture, space)))
            #expect(pixels == picture)
            #expect(description.pixelsPerPoint == 1)
            let profile = try #require(CGColorSpace(iccData: description.colorProfile as CFData))
            let differences = try zip(red(of: profile), red(of: space)).map { abs($0 - $1) }
            #expect(differences.max()! < 0.01)
        }
    }

    @Test func keepsTransparency() throws {
        let faint = Pixels(width: 4, height: 3) { x, y in UInt32(x * 85) << 24 | UInt32(x * 85) << 8 | UInt32(x * y) }
        #expect(try decoded(file(image(faint))).pixels.difference(to: faint) <= 1)
    }

    @Test(arguments: 1...8) func turnsTheImageAsItSays(orientation: Int) throws {
        let data = try file(image(picture), [kCGImagePropertyOrientation: orientation])
        let right = picture.width - 1, bottom = picture.height - 1
        let isOnItsSide = orientation > 4
        // Where each pixel comes from, as the EXIF standard describes it.
        let expected = Pixels(width: isOnItsSide ? 3 : 4, height: isOnItsSide ? 4 : 3) { x, y in
            switch orientation {
            case 1: picture[x, y]
            case 2: picture[right - x, y]
            case 3: picture[right - x, bottom - y]
            case 4: picture[x, bottom - y]
            case 5: picture[y, x]
            case 6: picture[y, bottom - x]
            case 7: picture[right - y, bottom - x]
            default: picture[right - y, x]
            }
        }
        #expect(try decoded(data).pixels == expected)
    }

    @Test func otherColorsBecomeSRGB() throws {
        let context = try #require(CGContext(
            data: nil, width: 5, height: 5, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceGray(),
            bitmapInfo: CGImageAlphaInfo.none.rawValue))
        context.setFillColor(gray: 1, alpha: 1)
        context.fill(CGRect(x: 0, y: 0, width: 5, height: 5))
        let grey = try #require(context.makeImage())
        let (pixels, description) = try decoded(file(grey))
        let profile = try #require(sRGB.copyICCData() as Data?)
        #expect(pixels.values.allSatisfy { $0 == 0xFFFF_FFFF })
        #expect(description.colorProfile == profile)
    }

    @Test(arguments: [(72.0, 1.0), (144, 2), (143.99, 2), (216, 3), (300, 1), (96, 1), (30, 1)])
    func onlyWholeMultiplesAreSharper(resolution: Double, scale: Double) throws {
        let properties: [CFString: Any] = [kCGImagePropertyDPIWidth: resolution, kCGImagePropertyDPIHeight: resolution]
        #expect(try decoded(file(image(picture), properties)).description.pixelsPerPoint == scale)
    }

    @Test func refusesRubbishAndGiants() throws {
        for rubbish in [Data(), Data("not an image".utf8), try file(image(picture)).prefix(40)] {
            #expect(throws: EncoderError.badInput) { try ImageFileReader.read(rubbish) }
        }
        #expect(PixelLimits.allow(width: 20_000, height: 10_000))
        #expect(!PixelLimits.allow(width: 20_000, height: 10_001))
        #expect(!PixelLimits.allow(width: 70_000, height: 10))
        #expect(!PixelLimits.allow(width: 0, height: 10) && !PixelLimits.allow(width: 10, height: -1))
    }
}
