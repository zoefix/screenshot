import ScreenshotCore
import Testing

@Suite struct RedactionTests {
    private let area = PixelRect(x: 20, y: 10, width: 60, height: 30)

    /// White with black stripes, three pixels wide.
    private var stripes: Bitmap {
        var bitmap = Bitmap(width: 102, height: 50, color: [255, 255, 255, 255])
        for stripe in 0..<17 { bitmap.fill(PixelRect(x: stripe * 6, y: 0, width: 3, height: 50), [0, 0, 0, 255]) }
        return bitmap
    }

    private func redacted(_ bitmap: Bitmap, _ area: PixelRect, _ redaction: Redaction) throws -> Bitmap {
        let width = bitmap.width, height = bitmap.height
        var result = bitmap
        try result.bytes.withUnsafeMutableBytes { bytes in
            try PixelCore.redact(
                bytes.baseAddress!, width: width, height: height, stride: width * 4, area: area, redaction)
        }
        return result
    }

    /// Whether everything around the area is as it was.
    private func isUntouched(_ result: Bitmap, around area: PixelRect) -> Bool {
        var result = result, original = stripes
        result.fill(area, [0, 0, 0, 0])
        original.fill(area, [0, 0, 0, 0])
        return result == original
    }

    @Test(arguments: [Redaction.Mode.pixelate, .blur], [0.0, 1.0])
    func leavesNothingOfTheStripes(mode: Redaction.Mode, strength: Double) throws {
        let result = try redacted(stripes, area, Redaction(mode: mode, strength: strength, scale: 1, seed: 3))
        let levels = (area.x..<area.x + area.width).flatMap { x in
            (area.y..<area.y + area.height).map { y in Int(result[x, y][1]) }
        }
        #expect(levels.min()! > 60 && levels.max()! < 195)
        #expect(isUntouched(result, around: area))
    }

    @Test func fillsWithTheColor() throws {
        let redaction = Redaction(mode: .fill, strength: 0, scale: 2, seed: 0, color: 0xFF453A)
        let result = try redacted(stripes, area, redaction)
        #expect(result[20, 10] == [0x3A, 0x45, 0xFF, 255])
        #expect(result[79, 39] == [0x3A, 0x45, 0xFF, 255])
        #expect(isUntouched(result, around: area))
    }

    @Test func theSeedDecides() throws {
        let redaction = Redaction(mode: .pixelate, strength: 0, scale: 1, seed: 3)
        var other = redaction
        other.seed = 4
        #expect(try redacted(stripes, area, redaction) == redacted(stripes, area, redaction))
        #expect(try redacted(stripes, area, redaction) != redacted(stripes, area, other))
    }

    @Test func areasMayReachBeyondTheImage() throws {
        let redaction = Redaction(mode: .fill, strength: 0, scale: 1, seed: 0)
        let result = try redacted(stripes, PixelRect(x: -30, y: 40, width: 60, height: 500), redaction)
        #expect(result[4, 49] == [0, 0, 0, 255] && result[4, 39] == [255, 255, 255, 255])
        #expect(isUntouched(result, around: PixelRect(x: 0, y: 40, width: 30, height: 10)))
        #expect(try redacted(stripes, PixelRect(x: 500, y: 0, width: 9, height: 9), redaction) == stripes)
    }

    @Test func refusesNonsense() {
        let valid = Redaction(mode: .blur, strength: 0.5, scale: 1, seed: 0)
        for value in [-1.0, 100, .nan] {
            let strange = [
                Redaction(mode: .blur, strength: value, scale: 1, seed: 0),
                Redaction(mode: .pixelate, strength: 0.5, scale: value, seed: 0),
            ]
            for redaction in strange {
                #expect(throws: CoreError.invalidArgument) { try redacted(stripes, area, redaction) }
            }
        }
        for area in [
            PixelRect(x: 0, y: 0, width: 0, height: 5), PixelRect(x: 0, y: 0, width: 5, height: -5),
            PixelRect(x: .min, y: 0, width: .max, height: 5),
        ] {
            #expect(throws: CoreError.invalidArgument) { try redacted(stripes, area, valid) }
        }
    }
}

@Suite struct PixelProbeTests {
    private let ink: [UInt8] = [20, 20, 20, 255]

    /// A white page with twenty letters on a line at y 30, each of them 6 wide and 9 high.
    private var page: Bitmap {
        var page = Bitmap(width: 240, height: 80, color: [255, 255, 255, 255])
        for letter in 0..<20 {
            let x = 30 + letter * 9
            page.fill(PixelRect(x: x, y: 30, width: 6, height: 1), ink)
            page.fill(PixelRect(x: x, y: 30, width: 1, height: 9), ink)
            page.fill(PixelRect(x: x + 5, y: 30, width: 1, height: 9), ink)
        }
        return page
    }

    @Test func findsTheLineOfText() {
        let line = page.read { PixelProbe.textLine(in: $0, scale: 1, x: 100, y: 35) }
        #expect(line == PixelRect(x: 30, y: 30, width: 177, height: 9))
        for (x, y) in [(100, 70), (240, 35), (Int.max, Int.min)] {
            let line = page.read { PixelProbe.textLine(in: $0, scale: 1, x: x, y: y) }
            #expect(line == nil, "\(x), \(y)")
        }
    }

    @Test func measuresHowFarAColorReaches() throws {
        let reach = try #require(page.read { PixelProbe.reach(in: $0, x: 33, y: 35, tolerance: 5) })
        #expect(reach == (left: 2, up: 4, right: 1, down: 44))
        let all = try #require(page.read { PixelProbe.reach(in: $0, x: 33, y: 35, tolerance: 255) })
        #expect(all == (left: 33, up: 35, right: 206, down: 44))
        for (x, y) in [(240, 0), (0, -1), (Int.max, Int.min)] {
            let isOutside = page.read { PixelProbe.reach(in: $0, x: x, y: y, tolerance: 5) } == nil
            #expect(isOutside, "\(x), \(y)")
        }
    }
}
