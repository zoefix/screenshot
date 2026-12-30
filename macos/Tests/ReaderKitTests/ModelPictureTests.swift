import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ReaderKit

struct ModelPictureTests {
    private func decode(_ picture: ModelPicture) throws -> Bitmap {
        let data = try #require(Data(base64Encoded: picture.image.base64))
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil)), sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        let result = try #require(Bitmap(width: image.width, height: image.height, colorSpace: sRGB))
        result.write { bytes, stride in
            CGContext(
                data: bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: stride, space: sRGB, bitmapInfo: Bitmap.info.rawValue
            )?.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        }
        return result
    }

    /// White on the left and black on the right, with a pattern of single red pixels that nobody may recognize later.
    private func makePicture(width: Int, height: Int, secret: CGRect) throws -> Bitmap {
        let sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        let picture = try #require(Bitmap(width: width, height: height, colorSpace: sRGB))
        picture.write { bytes, stride in
            for y in 0..<height {
                let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
                for x in 0..<width {
                    row[x] = secret.contains(CGPoint(x: x, y: y)) ? ((x + y) % 2 == 0 ? 0xFFFF0000 : 0xFFFFFFFF) : x < width / 2 ? 0xFFFFFFFF : 0xFF000000
                }
            }
        }
        return picture
    }

    @Test func coversWhatIsNobodysBusiness() throws {
        let secret = CGRect(x: 100, y: 60, width: 200, height: 40)
        let picture = try makePicture(width: 1200, height: 400, secret: secret)
        let small = try #require(ModelPicture(picture.surface, region: PixelRect(x: 0, y: 0, width: 1200, height: 400), scale: 2, covering: [secret]))
        #expect(small.image.mediaType == "image/jpeg")
        let result = try decode(small)
        #expect(result.width == 750 && result.height == 250)
        // Nothing red is left, neither in the box nor around it.
        for y in stride(from: 20, to: 90, by: 1) {
            for x in stride(from: 40, to: 210, by: 1) {
                let color = try #require(result.color(x: x, y: y))
                #expect(abs(Int(color.red) - Int(color.green)) < 24, "\(x), \(y)")
            }
        }
        let covered = try #require(result.color(x: 125, y: 50)), white = try #require(result.color(x: 300, y: 200)), black = try #require(result.color(x: 600, y: 200))
        #expect(abs(Int(covered.green) - 0x60) < 8 && white.green > 245 && black.green < 10)
    }

    @Test func staysSmallEnough() throws {
        let picture = try makePicture(width: 5120, height: 400, secret: .zero), region = PixelRect(x: 0, y: 0, width: 5120, height: 400)
        let sharp = try decode(#require(ModelPicture(picture.surface, region: region, scale: 1, covering: [])))
        #expect(sharp.width == 2048 && sharp.height == 160)
        // Never larger than it was, and only the region.
        let part = try decode(#require(ModelPicture(picture.surface, region: PixelRect(x: 2500, y: 10, width: 120, height: 60), scale: 1, covering: [])))
        #expect(part.width == 120 && part.height == 60)
        #expect(try #require(part.color(x: 20, y: 30)).green > 245 && #require(part.color(x: 100, y: 30)).green < 10)
    }
}
