import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import Testing

@Suite struct PixelCoreTests {
    private let blue: [UInt8] = [200, 120, 30, 255]
    private var content: Bitmap { Bitmap(width: 80, height: 60, color: blue) }

    /// Rounded corners and a shadow, with room for both.
    private let look = Look(
        scale: 2, cornerRadius: 8, shadowSigma: 5, shadowOffsetY: 4, shadowOpacity: 0.5, paddingTop: 16,
        paddingLeft: 20, paddingBottom: 24, paddingRight: 22)

    /// Three quarters of blue, the rest see-through in steps, so that rows and columns all differ.
    private var translucent: Bitmap {
        var bitmap = content
        for x in 60..<80 {
            let alpha = UInt8((80 - x) * 12)
            bitmap.fill(PixelRect(x: x, y: 0, width: 1, height: 60), [alpha / 2, alpha / 4, alpha, alpha])
        }
        return bitmap
    }

    @Test func knowsTheSizeOfTheFinishedImage() throws {
        let size = try PixelCore.size(contentWidth: 80, contentHeight: 60, look: look)
        #expect(size.width == 80 + 2 * (20 + 22) && size.height == 60 + 2 * (16 + 24))
        let plain = try PixelCore.size(contentWidth: 80, contentHeight: 60, look: Look())
        #expect(plain.width == 80 && plain.height == 60)
    }

    @Test func aPlainLookChangesNothing() throws {
        let rendered = try translucent.rendered(Look())
        #expect(rendered == translucent)
    }

    @Test func roundsTheCornersAndDropsAShadow() throws {
        let image = try content.rendered(look)
        #expect(image[0, 0] == [0, 0, 0, 0])
        #expect(image[40 + 40, 32 + 30] == blue)
        #expect(image[40 + 40, 32] == blue, "the middle of the upper edge")
        let corner = image[40, 32]
        #expect(corner[..<3].allSatisfy { $0 == 0 } && corner[3] < 128, "only shadow where the corner was")
        let below = image[40 + 40, 32 + 60 + 2]
        #expect(below[..<3].allSatisfy { $0 == 0 } && below[3] > 64, "the shadow is moved down")
    }

    @Test func paintsColorsAndPicturesBehindTheImage() throws {
        var look = Look(paddingTop: 10, paddingLeft: 10, paddingBottom: 10, paddingRight: 10)
        look.stops = [ColorStop(position: 0, red: 10, green: 20, blue: 30)]
        #expect(try content.rendered(look)[0, 0] == [30, 20, 10, 255])

        look.stops.append(ColorStop(position: 1, red: 250, green: 240, blue: 230))
        look.gradientAngle = 90
        let gradient = try content.rendered(look)
        #expect(gradient[0, 0] == [30, 20, 10, 255])
        #expect(gradient[99, 79] == [230, 240, 250, 255])
        #expect(gradient[10, 10] == blue)

        let picture = Bitmap(width: 3, height: 2, color: [1, 2, 3, 255])
        let covered = try picture.read { backdrop in
            look.backdrop = backdrop
            return try content.rendered(look)
        }
        #expect(covered[0, 0] == [1, 2, 3, 255])
        #expect(covered[50, 40] == blue)
    }

    @Test func laysAStampOverEverythingElse() throws {
        let line = Bitmap(width: 5, height: 3, color: [0, 0, 0, 255])
        var expected = try content.rendered(look)
        // From the last row of the image down into the shadow.
        expected.fill(PixelRect(x: 70, y: 91, width: 5, height: 3), [0, 0, 0, 255])
        let (image, file) = try line.read { stamp in
            var look = look
            look.stamp = Look.Stamp(image: stamp, left: 70, top: 91)
            return (try content.rendered(look), try content.read { try PixelCore.png($0, look: look) })
        }
        #expect(image == expected)
        #expect(try DecodedImage(file).bitmap.difference(to: expected) <= 1)
    }

    @Test(arguments: [(160, 0), (0, 138), (-1, 0), (0, -1)]) func refusesAStampBeyondTheCanvas(left: Int, top: Int) throws {
        // The canvas is 164 pixels wide and 140 high.
        let line = Bitmap(width: 5, height: 3, color: [0, 0, 0, 255])
        line.read { stamp in
            var look = look
            look.stamp = Look.Stamp(image: stamp, left: left, top: top)
            #expect(throws: CoreError.invalidArgument) { try content.rendered(look) }
        }
    }

    @Test func theSystemReadsThePNGOfALook() throws {
        let profile = try #require(CGColorSpace(name: CGColorSpace.displayP3)?.copyICCData() as Data?)
        let file = try content.read {
            try PixelCore.png($0, look: look, colorProfile: profile, pixelsPerPoint: 2)
        }
        let decoded = try DecodedImage(file)
        #expect(decoded.hasAlpha)
        #expect(decoded.bitmap[0, 0][3] == 0)
        #expect(try decoded.bitmap.difference(to: content.rendered(look)) <= 1)
        #expect(decoded.properties[kCGImagePropertyProfileName] as? String == "Display P3")
        let resolution = try #require(decoded.properties[kCGImagePropertyDPIWidth] as? Double)
        #expect(abs(resolution - 144) < 0.1)
    }

    @Test(arguments: [1, 4, 9]) func theSystemReadsAPlainPNG(effort: Int) throws {
        let opaque = try DecodedImage(content.read { try PixelCore.png($0, effort: effort) })
        #expect(!opaque.hasAlpha)
        #expect(opaque.bitmap == content)

        let faint = try DecodedImage(translucent.read { try PixelCore.png($0, effort: effort) })
        #expect(faint.hasAlpha)
        #expect(faint.bitmap.difference(to: translucent) <= 1)
    }

    @Test func theSystemReadsAWebP() throws {
        let lossless = try DecodedImage(content.read { try PixelCore.webp($0, quality: 0, lossless: true) })
        #expect(lossless.bitmap == content)

        let profile = CGColorSpace(name: CGColorSpace.displayP3)?.copyICCData() as Data?
        let lossy = try DecodedImage(translucent.read { try PixelCore.webp($0, colorProfile: profile, quality: 0.9) })
        #expect(lossy.hasAlpha)
        #expect(lossy.bitmap.width == 80 && lossy.bitmap.height == 60)
        #expect(lossy.bitmap[79, 30][3] == 12)
        #expect(lossy.properties[kCGImagePropertyProfileName] as? String == "Display P3")
    }

    @Test func refusesWhatMakesNoSense() {
        for effort in [-1, 0, 10, 1000] {
            #expect(throws: CoreError.invalidArgument) { try content.read { try PixelCore.png($0, effort: effort) } }
        }
        for quality in [-0.1, 1.1, .nan] {
            #expect(throws: CoreError.invalidArgument) { try content.read { try PixelCore.webp($0, quality: quality) } }
        }
        #expect(throws: CoreError.invalidArgument) { try content.rendered(Look(scale: .nan)) }
        #expect(throws: CoreError.invalidArgument) {
            try PixelCore.size(contentWidth: -1, contentHeight: 60, look: Look())
        }
        #expect(throws: CoreError.invalidArgument) {
            try content.read { image in
                var pixels = [UInt8](repeating: 0, count: 79 * 60 * 4)
                try pixels.withUnsafeMutableBytes {
                    try PixelCore.render(
                        image, look: Look(), into: $0.baseAddress!, width: 79, height: 60, stride: 79 * 4)
                }
            }
        }
    }
}
