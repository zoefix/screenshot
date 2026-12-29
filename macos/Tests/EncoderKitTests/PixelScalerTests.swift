import CoreGraphics
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import EncoderKit

@Suite struct PixelScalerTests {
    /// Large squares of different colors, 40 pixels wide.
    private func squares(_ width: Int, _ height: Int) -> Pixels {
        Pixels(width: width, height: height) { x, y in
            let red = UInt32(x / 40 * 50 % 256), green = UInt32(y / 40 * 90 % 256)
            return 0xFF00_0080 | red << 16 | green << 8
        }
    }

    @Test(arguments: [(400, 700), (401, 333)]) func onePixelPerPoint(width: Int, height: Int) throws {
        let image = squares(width, height)
        let file = try image.read { try PixelScaler.reduced($0, by: 2) }
        let reduced = Pixels(file.image)
        #expect(reduced.width == (width + 1) / 2 && reduced.height == (height + 1) / 2)
        // The middle of each square, away from the edges.
        var largest = 0
        for y in stride(from: 10, to: reduced.height - 5, by: 20) {
            for x in stride(from: 10, to: reduced.width - 5, by: 20) {
                largest = max(largest, largestDifference(reduced[x, y], image[x * 2, y * 2]))
            }
        }
        #expect(largest <= 2)
    }

    @Test func stripsLeaveNoSeams() throws {
        // Slowly brighter from line to line, ten lines at a time.
        let image = Pixels(width: 100, height: 400) { _, y in 0xFF00_0000 | UInt32(y / 2) * 0x0001_0101 }
        let file = try image.read { try PixelScaler.reduced($0, by: 2, portion: 500) }
        let reduced = Pixels(file.image)
        let column = (0..<reduced.height).map { Int(reduced[25, $0] & 0xFF) }
        #expect(column.count == 200)
        #expect(zip(column, column.dropFirst()).allSatisfy { (0...2).contains($1 - $0) })
        #expect(abs(column[100] - 100) <= 1)
    }

    @Test func aPreviewShowsEverythingInSmall() throws {
        let image = Pixels(width: 100, height: 3000) { _, y in y < 1500 ? 0xFFFF_0000 : 0xFF00_00FF }
        let preview = try image.read { try PixelScaler.preview(of: $0, fitting: CGSize(width: 80, height: 300)) }
        let pixels = preview.read { Pixels($0) }
        #expect(pixels.width == 10 && pixels.height == 300)
        #expect(pixels[5, 0] == 0xFFFF_0000 && pixels[5, 149] == 0xFFFF_0000)
        #expect(pixels[5, 150] == 0xFF00_00FF && pixels[5, 299] == 0xFF00_00FF)
    }

    @Test func aPreviewIsNeverLargerThanTheImage() throws {
        let image = squares(90, 50)
        let preview = try image.read { try PixelScaler.preview(of: $0, fitting: CGSize(width: 900, height: 900)) }
        #expect(preview.read { Pixels($0) } == image)
        let sizes: [(Double, Double)] = [(0, 10), (10, -1), (.nan, 10)]
        for (width, height) in sizes {
            let size = CGSize(width: width, height: height)
            #expect(throws: EncoderError.badInput) {
                try image.read { try PixelScaler.preview(of: $0, fitting: size) }
            }
        }
    }
}
