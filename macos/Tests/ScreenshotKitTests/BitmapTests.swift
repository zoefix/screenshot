import CoreGraphics
import ScreenshotCore
import Testing
@testable import ScreenshotKit

@Suite struct BitmapTests {
    /// Three by two pixels, each of which knows its place: 0xFF0000yx.
    private func numbered(_ width: Int = 3, _ height: Int = 2) -> Bitmap {
        let bitmap = Bitmap(width: width, height: height, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)!
        bitmap.write { bytes, stride in
            for y in 0..<height {
                let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
                for x in 0..<width { row[x] = 0xFF00_0000 | UInt32(y << 4 | x) }
            }
        }
        return bitmap
    }

    private func rows(_ bitmap: Bitmap?) -> [[UInt32]]? {
        bitmap?.read { image in
            (0..<image.height).map { y in
                let row = (image.data + y * image.stride).assumingMemoryBound(to: UInt32.self)
                return (0..<image.width).map { row[$0] & 0xFF }
            }
        }
    }

    @Test func turnsClockwise() {
        #expect(rows(numbered()) == [[0x00, 0x01, 0x02], [0x10, 0x11, 0x12]])
        #expect(rows(numbered().turned(quarters: 1, flipped: false)) == [[0x10, 0x00], [0x11, 0x01], [0x12, 0x02]])
        #expect(rows(numbered().turned(quarters: 2, flipped: false)) == [[0x12, 0x11, 0x10], [0x02, 0x01, 0x00]])
        #expect(rows(numbered().turned(quarters: -1, flipped: false)) == [[0x02, 0x12], [0x01, 0x11], [0x00, 0x10]])
    }

    @Test func flipsAfterTurning() {
        #expect(rows(numbered().turned(quarters: 0, flipped: true)) == [[0x02, 0x01, 0x00], [0x12, 0x11, 0x10]])
        #expect(rows(numbered().turned(quarters: 1, flipped: true)) == [[0x00, 0x10], [0x01, 0x11], [0x02, 0x12]])
    }

    @Test func nothingToDoCostsNothing() {
        let bitmap = numbered()
        #expect(bitmap.turned(quarters: 4, flipped: false) === bitmap)
    }

    @Test func copiesAPart() {
        #expect(rows(numbered().copy(PixelRect(x: 1, y: 1, width: 2, height: 1))) == [[0x11, 0x12]])
        // What lies outside is left out.
        #expect(rows(numbered().copy(PixelRect(x: 2, y: 0, width: 9, height: 9))) == [[0x02], [0x12]])
    }

    @Test func holdsWhatNoGraphicsProcessorCould() {
        #expect(numbered(8, 20_000).copy(PixelRect(x: 0, y: 19_999, width: 8, height: 1))?.height == 1)
    }
}
