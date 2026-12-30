import CoreGraphics
import CoreVideo
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct PainterTests {
    /// The colors of a picture for Vision, each of them `0xRRGGBB`.
    private struct Colors {
        let buffer: CVPixelBuffer

        var width: Int { CVPixelBufferGetWidth(buffer) }
        var height: Int { CVPixelBufferGetHeight(buffer) }

        subscript(x: Int, y: Int) -> UInt32 {
            CVPixelBufferLockBaseAddress(buffer, .readOnly)
            defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
            let place = y * CVPixelBufferGetBytesPerRow(buffer) + x * 4
            return CVPixelBufferGetBaseAddress(buffer)!.load(fromByteOffset: place, as: UInt32.self) & 0xFF_FFFF
        }
    }

    /// A different one for every pixel.
    private func color(_ x: Int, _ y: Int) -> UInt32 {
        let red = x % 256, green = y % 256, blue = x / 256 * 16 + y / 256
        return UInt32(red << 16 | green << 8 | blue)
    }

    private func paint(_ picture: Bitmap, region: CGRect, scale: Double) throws -> [(tile: Tile, colors: Colors)] {
        let painter = Painter(job: try CheckedJob(ReadJob(region: region, scale: scale), of: picture.surface))
        return try Tiling.tiles(for: region.size, scale: scale).joined().map { tile in
            (tile: tile, colors: Colors(buffer: try painter.picture(of: tile)))
        }
    }

    @Test func aRegionKeepsItsPixels() throws {
        let picture = try pixels(width: 300, height: 200) { x, y in 0xFF00_0000 | color(x, y) }
        let colors = try paint(picture, region: CGRect(x: 40, y: 30, width: 200, height: 120), scale: 2)[0].colors
        #expect(colors.width == 264 && colors.height == 184)
        #expect(CVPixelBufferGetPixelFormatType(colors.buffer) == kCVPixelFormatType_32BGRA)
        for (x, y) in [(0, 0), (199, 0), (0, 119), (199, 119), (77, 55)] {
            #expect(colors[32 + x, 32 + y] == color(40 + x, 30 + y))
        }
        // The color of the corner goes on around it.
        for (x, y) in [(0, 0), (31, 90), (263, 183), (100, 31), (232, 60)] {
            #expect(colors[x, y] == color(40, 30))
        }
    }

    @Test func aLargeRegionIsCutWithoutAnyChange() throws {
        let picture = try pixels(width: 2720, height: 1510) { x, y in 0xFF00_0000 | color(x, y) }
        let parts = try paint(picture, region: CGRect(x: 20, y: 10, width: 2700, height: 1500), scale: 2)
        #expect(parts.count == 3)
        for (tile, colors) in parts {
            let left = 20 + Int(tile.area.minX), top = 10 + Int(tile.area.minY)
            let (right, bottom) = (tile.width - 1, tile.height - 1)
            for (x, y) in [(0, 0), (right, 0), (0, bottom), (right, bottom), (1034, 567)] {
                #expect(colors[x, y] == color(left + x, top + y))
            }
        }
    }

    @Test func smallTextBecomesTwiceAsLarge() throws {
        let picture = try pixels(width: 100, height: 60) { x, _ in x < 50 ? 0xFF00_0000 : 0xFFFF_FFFF }
        let colors = try paint(picture, region: CGRect(x: 0, y: 0, width: 100, height: 60), scale: 1)[0].colors
        #expect(colors.width == 264 && colors.height == 184)
        #expect(colors[32 + 85, 92] & 0xFF < 8 && colors[32 + 115, 92] & 0xFF > 247)
    }

    @Test func transparentPartsAreWhite() throws {
        let picture = try pixels(width: 80, height: 80) { x, y in x > 40 && y > 40 ? 0xFF12_3456 : 0 }
        let colors = try paint(picture, region: CGRect(x: 0, y: 0, width: 80, height: 80), scale: 2)[0].colors
        #expect(colors[0, 0] == 0xFF_FFFF && colors[40, 40] == 0xFF_FFFF)
        #expect(colors[32 + 60, 32 + 60] == 0x12_3456)
    }
}
