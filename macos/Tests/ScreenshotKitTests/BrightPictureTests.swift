import CoreGraphics
import IOSurface
import ScreenshotCore
import Testing
@testable import ScreenshotKit

struct BrightPictureTests {
    private static let height = 8

    /// Columns of ten pixels, each so many times as bright as white. `top` is another picture for the first row.
    private func screen(_ columns: [Double], top: [Double]? = nil) throws -> CGImage {
        let space = try #require(CGColorSpace(name: CGColorSpace.extendedLinearSRGB))
        let info = CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.floatComponents.rawValue | CGBitmapInfo.byteOrder16Little.rawValue
        let context = try #require(CGContext(
            data: nil, width: columns.count * 10, height: Self.height, bitsPerComponent: 16, bytesPerRow: 0, space: space, bitmapInfo: info))
        func fill(_ columns: [Double], y: Int, height: Int) throws {
            for (index, value) in columns.enumerated() {
                context.setFillColor(try #require(CGColor(colorSpace: space, components: [value, value, value, 1])))
                context.fill(CGRect(x: index * 10, y: y, width: 10, height: height))
            }
        }
        try fill(columns, y: 0, height: Self.height)
        if let top { try fill(top, y: Self.height - 1, height: 1) }
        return try #require(context.makeImage())
    }

    /// How bright a pixel is, as it is stored: not linear, and 1 is white. Not every Mac has a type for half floats.
    private func value(_ picture: BrightPicture, _ x: Int, _ y: Int) -> Double {
        picture.surface.lock(options: .readOnly, seed: nil)
        defer { picture.surface.unlock(options: .readOnly, seed: nil) }
        let bits = (picture.surface.baseAddress + y * picture.surface.bytesPerRow + x * 8).load(as: UInt16.self)
        let exponent = Int(bits >> 10 & 0x1F), fraction = Double(bits & 0x3FF) / 1024
        return exponent == 0 ? 0 : Double(sign: .plus, exponent: exponent - 15, significand: 1 + fraction)
    }

    private func whole(_ image: CGImage) -> PixelRect { PixelRect(x: 0, y: 0, width: image.width, height: image.height) }

    @Test func thereIsNoneOfAnOrdinaryPicture() throws {
        let image = try screen([0, 0.5, 1])
        #expect(BrightPicture(image, region: whole(image)) == nil)
    }

    @Test func onlyThePartCounts() throws {
        let image = try screen([1, 4, 0.5])
        #expect(BrightPicture(image, region: PixelRect(x: 0, y: 0, width: 10, height: Self.height)) == nil)
        let part = try #require(BrightPicture(image, region: PixelRect(x: 5, y: 2, width: 20, height: 4)))
        #expect(part.width == 20 && part.height == 4)
        // 4 in linear light.
        #expect(abs(value(part, 0, 0) - 1) < 0.01 && abs(value(part, 5, 0) - 1.825) < 0.01 && abs(value(part, 19, 3) - 0.735) < 0.01)
    }

    @Test func itsRowsCountFromTheTop() throws {
        let image = try screen([1, 1], top: [2, 2])
        let upper = try #require(BrightPicture(image, region: PixelRect(x: 0, y: 0, width: 20, height: 2)))
        #expect(value(upper, 3, 0) > 1.3 && abs(value(upper, 3, 1) - 1) < 0.01)
        #expect(BrightPicture(image, region: PixelRect(x: 0, y: 1, width: 20, height: 7)) == nil)
    }

    @Test func nothingShinesThroughWhatWasDrawn() throws {
        let image = try screen([3, 3]), picture = try #require(BrightPicture(image, region: whole(image)))
        let count = 20 * Self.height
        let before = [UInt32](repeating: 0xFFFF_FFFF, count: count)
        var after = before
        after[2 * 20 + 7] = 0xFF10_2030
        func compare(_ width: Int) -> BrightPicture? {
            before.withUnsafeBytes { old in
                after.withUnsafeBytes { new in
                    picture.without(
                        changesFrom: PixelImage(data: old.baseAddress!, width: width, height: Self.height, stride: 80),
                        to: PixelImage(data: new.baseAddress!, width: width, height: Self.height, stride: 80))
                }
            }
        }
        let result = try #require(compare(20))
        #expect(value(result, 7, 2) == 1 && value(result, 6, 2) > 1.5 && value(result, 8, 2) > 1.5 && value(result, 7, 3) > 1.5)
        #expect(value(picture, 7, 2) > 1.5, "the one before stays as it is")
        #expect(compare(19) == nil)
    }
}
