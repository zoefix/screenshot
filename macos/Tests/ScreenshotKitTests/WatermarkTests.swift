import CoreGraphics
import CoreText
import Foundation
import ScreenshotCore
import Testing
@testable import ScreenshotKit

@Suite struct WatermarkTests {
    private static let size = (width: 960, height: 540)

    /// Around an image of 480 by 270 points at two pixels per point.
    private func look(_ backdrop: BackdropChoice = .paper, padding: Double = 56, ratio: Double? = nil, shadow: OutputLook.Shadow? = nil) -> Look {
        let look = OutputLook(shadow: shadow, backdrop: Backdrop(backdrop, solid: ""), padding: .init(all: padding), ratio: ratio)
        return Look(look, around: Self.size, scale: 2)
    }

    private func line(_ text: String = "© Aurora", on look: Look) throws -> Watermark {
        try #require(Watermark(text, on: look, around: Self.size))
    }

    private func picture(_ width: Int, _ height: Int, _ color: (_ x: Int, _ y: Int) -> UInt32) throws -> Bitmap {
        let bitmap = try #require(Bitmap(width: width, height: height, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!))
        bitmap.write { bytes, stride in
            for y in 0..<height {
                let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
                for x in 0..<width { row[x] = color(x, y) }
            }
        }
        return bitmap
    }

    /// Every pixel as `0xAARRGGBB`.
    private func pixels(_ bitmap: Bitmap) -> [UInt32] {
        bitmap.read { image in
            (0..<image.height).flatMap { y -> [UInt32] in
                let row = (image.data + y * image.stride).assumingMemoryBound(to: UInt32.self)
                return (0..<image.width).map { row[$0] }
            }
        }
    }

    // MARK: Place

    /// The canvas is 1184 by 764 pixels, and the last 112 rows are below the image.
    @Test func standsInTheMiddleBelowTheImage() throws {
        let line = try line(on: look()), area = line.area
        #expect(line.size == 13 && area.y >= 652 && area.y + area.height <= 764)
        #expect(abs(2 * area.x + area.width - 1184) <= 6)
        // Fonts have more above their letters than below them.
        #expect(abs(2 * area.y + area.height - (652 + 764)) <= 24)
        #expect((20...60).contains(area.height) && (80...160).contains(area.width))
    }

    @Test func growsWithTheRoomAndVanishesWithoutIt() {
        #expect(Watermark.size(in: 400) == 13 && Watermark.size(in: 56) == 13)
        #expect(abs((Watermark.size(in: 30) ?? 0) - 10.8) < 0.001 && Watermark.size(in: 20) != nil)
        #expect(Watermark.size(in: 19) == nil && Watermark.size(in: 0) == nil)
        #expect(Watermark("Aurora", on: look(padding: 16), around: Self.size) == nil)
        // Where a ratio makes room below, there is some.
        #expect(Watermark("Aurora", on: look(padding: 16, ratio: 1), around: Self.size) != nil)
    }

    @Test(arguments: [
        "Aurora", "浮水印 © 2026", "नमस्ते", "مرحبا", "👍🏽 Aurora", String(repeating: "W", count: 60), String(repeating: "國", count: 60),
    ])
    func neverLeavesItsStrip(text: String) throws {
        let narrow = (width: 90, height: 300), settings = OutputLook(backdrop: .wallpaper, padding: .init(all: 24))
        let look = Look(settings, around: narrow, scale: 2), line = try #require(Watermark(text, on: look, around: narrow))
        let canvas = try PixelCore.size(contentWidth: narrow.width, contentHeight: narrow.height, look: look), area = line.area
        #expect(area.x >= 0 && area.x + area.width <= canvas.width)
        #expect(area.y >= 48 + narrow.height && area.y + area.height <= canvas.height)
        // The core takes nothing that does not fit.
        let size = try look.withWatermark(text, around: narrow) { look in
            #expect(look.stamp != nil)
            return try PixelCore.size(contentWidth: narrow.width, contentHeight: narrow.height, look: look)
        }
        #expect(size == canvas)
    }

    /// A preview shows the same as the file, only smaller.
    @Test func isTheSameAtAnyScale() throws {
        let settings = OutputLook(backdrop: Backdrop(.dawn, solid: ""), padding: .init(all: 40), ratio: 4.0 / 3)
        let large = try line(on: Look(settings, around: Self.size, scale: 2))
        let half = (width: 480, height: 270), small = try #require(Watermark(large.text, on: Look(settings, around: half, scale: 1), around: half))
        #expect(small.size == large.size && small.isWhite == large.isWhite)
        #expect(abs(small.area.x * 2 - large.area.x) <= 5 && abs(small.area.y * 2 - large.area.y) <= 5)
        #expect(abs(small.area.width * 2 - large.area.width) <= 6 && abs(small.area.height * 2 - large.area.height) <= 6)
    }

    // MARK: Color

    @Test func isEasyToReadOnAnyBackdrop() throws {
        let shadows: [OutputLook.Shadow?] = [.system, .soft, nil]
        let backdrops: [(BackdropChoice, Bool)] = [(.paper, false), (.mist, false), (.dawn, false), (.graphite, true), (.dusk, true)]
        for shadow in shadows {
            for (backdrop, isWhite) in backdrops { #expect(try line(on: look(backdrop, shadow: shadow)).isWhite == isWhite, "\(backdrop)") }
        }
    }

    @Test func looksAtThePartOfAPictureThatIsBehindIt() throws {
        // Light above, dark below, and the other way round.
        let dark = try picture(60, 40) { _, y in y < 30 ? 0xFFFF_FFFF : 0xFF10_1010 }
        let light = try picture(60, 40) { _, y in y < 30 ? 0xFF10_1010 : 0xFFFF_FFFF }
        for (picture, isWhite) in [(dark, true), (light, false)] {
            let found = try picture.read { image in
                var look = look()
                look.backdrop = image
                return try line(on: look).isWhite
            }
            #expect(found == isWhite)
        }
    }

    @Test func aShadowMakesTheGroundDarker() {
        let area = PixelRect(x: 500, y: 700, width: 180, height: 16), canvas = (width: 1184, height: 764)
        let bright = look().ground(behind: area, on: canvas), dim = look(shadow: .system).ground(behind: area, on: canvas)
        #expect(bright.x > 0.9 && dim.x < bright.x - 0.1 && dim.x > 0.6)
    }

    /// The core paints exactly this at that place.
    @Test(arguments: [BackdropChoice.dawn, .dusk, .graphite]) func knowsTheColorOfTheGround(backdrop: BackdropChoice) throws {
        let image = try picture(960, 540) { _, _ in 0xFFFF_FFFF }, result = try picture(1184, 764) { _, _ in 0 }
        let look = look(backdrop, shadow: .system)
        try image.read { image in
            try result.write { try PixelCore.render(image, look: look, into: $0, width: 1184, height: 764, stride: $1) }
        }
        let area = PixelRect(x: 560, y: 706, width: 64, height: 4), found = look.ground(behind: area, on: (1184, 764))
        let color = try #require(result.color(x: 592, y: 708)), painted = [color.red, color.green, color.blue].map { Double($0) }
        let differences = zip([found.x, found.y, found.z], painted).map { abs($0 * 255 - $1) }
        #expect((differences.max() ?? 255) < 5, "\(differences)")
    }

    // MARK: Picture

    @Test func letsSomeOfTheGroundThrough() throws {
        for (backdrop, isWhite) in [(BackdropChoice.graphite, true), (BackdropChoice.paper, false)] {
            let line = try line(on: look(backdrop)), picture = try #require(line.picture())
            #expect(picture.width == line.area.width && picture.height == line.area.height)
            let pixels = pixels(picture), strongest = pixels.map { $0 >> 24 }.max() ?? 0
            #expect((174...182).contains(strongest), "70 percent of 255")
            #expect(pixels.contains(0))
            let areGray = pixels.allSatisfy { pixel -> Bool in
                let alpha = Int(pixel >> 24), shade = isWhite ? alpha : 0
                let channels: [Int] = [Int(pixel >> 16 & 0xFF), Int(pixel >> 8 & 0xFF), Int(pixel & 0xFF)]
                return channels.allSatisfy { abs($0 - shade) <= 1 }
            }
            #expect(areGray)
        }
    }

    @Test func theFontIsMedium() throws {
        let font = try #require(Watermark.font(13)), traits = CTFontCopyTraits(font) as NSDictionary
        let weight = try #require(traits[kCTFontWeightTrait] as? Double)
        #expect(abs(weight - 0.23) < 0.05 && CTFontGetSize(font) == 13)
    }

    @Test func leavesTheImageAlone() throws {
        let image = try picture(960, 540) { x, y -> UInt32 in
            let red = UInt32(x * 7 % 251), green = UInt32(y * 5 % 241)
            return 0xFF00_0000 | red << 16 | green << 8
        }
        let look = look(.dusk, shadow: .soft)
        func rendered(_ text: String?) throws -> [UInt32] {
            let result = try picture(1184, 764) { _, _ in 0 }
            try look.withWatermark(text, around: Self.size) { look in
                try image.read { image in
                    try result.write { try PixelCore.render(image, look: look, into: $0, width: 1184, height: 764, stride: $1) }
                }
            }
            return pixels(result)
        }
        let without = try rendered(nil), with = try rendered("© Aurora"), blank = try rendered(" ")
        let changed = without.indices.filter { without[$0] != with[$0] }
        #expect(changed.count > 500 && blank == without)
        #expect((changed.first ?? 0) / 1184 >= 652, "only below the image")
    }

    // MARK: Text

    @Test func isOneShortLine() {
        #expect(Watermark.cleaned(" © Aurora\r\n 2026 ") == "© Aurora  2026")
        #expect(Watermark.cleaned(" \n\t ") == nil && Watermark.cleaned("") == nil)
        #expect(Watermark.cleaned(String(repeating: "長", count: 99))?.count == Watermark.longest)
    }
}
