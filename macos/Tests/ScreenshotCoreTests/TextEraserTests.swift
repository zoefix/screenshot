import AppKit
import CoreText
import ScreenshotCore
import Testing

@Suite struct TextEraserTests {
    /// A line in each script, and by how much its weight may be wrong. Hiragino is lighter than its weights are called.
    private let samples: [(text: String, isDense: Bool, slack: Double)] = [
        ("Getting started with Aurora", false, 50), ("最近使用的項目", true, 50), ("こんにちは世界", true, 65),
    ]
    private let weights: [(font: NSFont.Weight, number: Double)] = [
        (.regular, 400), (.medium, 500), (.semibold, 600), (.bold, 700),
    ]
    /// On a page, on a dark page and on a button.
    private let colors: [(ink: UInt32, paper: UInt32)] = [
        (0x000000, 0xFFFFFF), (0xFFFFFF, 0x1E1E20), (0xFFFFFF, 0x0A6EE6),
    ]

    private func erased(
        _ lines: [PixelRect], from page: Bitmap, scale: Double
    ) throws -> (page: Bitmap, results: [TextEraser.Result]) {
        let width = page.width, height = page.height
        var page = page
        let results = try page.bytes.withUnsafeMutableBytes { bytes in
            try TextEraser.erase(
                lines, from: bytes.baseAddress!, width: width, height: height, stride: width * 4, scale: scale)
        }
        return (page, results)
    }

    private func measured(_ line: PixelRect, on page: Bitmap, scale: Double, isDense: Bool = false) -> TextLook? {
        page.read { TextEraser.look(of: line, in: $0, scale: scale, isDense: isDense) }
    }

    /// Weights are only told apart where a point has two pixels.
    @Test(arguments: [(13.0, 2.0), (17, 2), (34, 2), (13, 1), (17, 1)])
    func measuresTextAndTakesItOff(points: Double, scale: Double) throws {
        for (text, isDense, slack) in samples {
            for (weight, number) in weights {
                for (ink, paper) in colors {
                    let name = "\(text) in \(number), \(ink) on \(paper)"
                    let font = NSFont.systemFont(ofSize: points, weight: weight)
                    let width = Int(points * scale * 16), height = Int(points * scale * 3)
                    let blank = Bitmap(width: width, height: height, color: paper.pixel)
                    var page = blank
                    let outlines = try page.write(text, font, ink, x: 12.15, baseline: points * 2, scale: scale)

                    let found = measured(outlines.pixels(), on: page, scale: scale, isDense: isDense)
                    let look = try #require(found, "\(name)")
                    let size = isDense ? Double(outlines.height) : Double(font.capHeight) * scale
                    let tolerance = scale == 1 ? 0.8 : 0.5
                    #expect(look.color.isClose(to: ink) && look.background == paper, "\(name)")
                    #expect(abs(look.height - size) < tolerance, "\(name)")
                    #expect(scale == 1 || abs(look.weight - number) < slack, "\(name)")
                    #expect(!look.isMonospaced && look.ink.isClose(to: outlines.pixels()), "\(name)")

                    for growth in [0, 3, -2] {
                        let result = try erased([outlines.pixels(grownBy: growth)], from: page, scale: scale)
                        let isBlank = result.page == blank
                        #expect(isBlank && result.results == [.flat], "\(name), box larger by \(growth)")
                    }
                }
            }
        }
    }

    @Test func noticesFixedWidths() throws {
        for text in ["let result = fetch(url)", "npm install screenshot"] {
            var page = Bitmap(width: 500, height: 80, color: [255, 255, 255, 255])
            let font = NSFont.monospacedSystemFont(ofSize: 13, weight: .regular)
            let outlines = try page.write(text, font, 0, x: 12.15, baseline: 25, scale: 2)
            let found = measured(outlines.pixels(), on: page, scale: 2)
            let look = try #require(found, "\(text)")
            #expect(look.isMonospaced, "\(text)")
        }
    }

    /// The button has a border and an icon, and under the text there is a line that is longer than that.
    @Test(arguments: [1.0, 2.0]) func leavesEverythingElseOnAButton(scale: Double) throws {
        var button = Bitmap(width: Int(220 * scale), height: Int(80 * scale), color: [255, 255, 255, 255])
        try button.draw(scale: scale) { context in
            let shapes: [(rect: CGRect, radius: CGFloat, color: UInt32)] = [
                (CGRect(x: 20, y: 24, width: 170, height: 36), 8, 0x96969B),
                (CGRect(x: 21, y: 25, width: 168, height: 34), 7, 0x0A6EE6),
                (CGRect(x: 32, y: 35, width: 14, height: 14), 7, 0xFFFFFF),
                (CGRect(x: 36, y: 39, width: 6, height: 6), 3, 0x0A6EE6),
                (CGRect(x: 56, y: 31, width: 122, height: 1), 0, 0xA0C8FA),
            ]
            for (rect, radius, color) in shapes {
                context.addPath(CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil))
                context.setFillColor(color.color)
                context.fillPath()
            }
        }
        for text in ["Create project", "建立專案"] {
            for (weight, number) in weights {
                var page = button
                let font = NSFont.systemFont(ofSize: 13, weight: weight)
                let outlines = try page.write(text, font, 0xFFFFFF, x: 56.3, baseline: 42.5, scale: scale)
                for growth in [0, 3, -2] {
                    let result = try erased([outlines.pixels(grownBy: growth)], from: page, scale: scale)
                    let isButton = result.page == button
                    #expect(isButton && result.results == [.flat], "\(text) in \(number), box larger by \(growth)")
                }
            }
        }
    }

    @Test(arguments: [1.0, 2.0]) func goesOnWithAGradient(scale: Double) throws {
        let width = Int(240 * scale), height = Int(60 * scale)
        let first: [Double] = [255, 144, 74], last: [Double] = [208, 80, 0]
        var gradient = Bitmap(width: width, height: height)
        for y in 0..<height {
            let share = Double(y) / Double(height - 1)
            let levels = (0..<3).map { (channel: Int) -> UInt8 in
                UInt8((first[channel] + (last[channel] - first[channel]) * share).rounded())
            }
            gradient.fill(PixelRect(x: 0, y: y, width: width, height: 1), levels + [255])
        }
        for text in ["Create project", "建立專案", "プロジェクト"] {
            var page = gradient
            let font = NSFont.systemFont(ofSize: 17, weight: .medium)
            let outlines = try page.write(text, font, 0xFFFFFF, x: 40.3, baseline: 35, scale: scale)
            for growth in [0, 3, -2] {
                let result = try erased([outlines.pixels(grownBy: growth)], from: page, scale: scale)
                let difference = result.page.difference(to: gradient)
                #expect(difference <= 2 && result.results == [.gradient], "\(text), box larger by \(growth)")
            }
        }
    }

    @Test(arguments: [1.0, 2.0]) func makesUpWhatWasOnAPicture(scale: Double) throws {
        let width = Int(240 * scale), height = Int(60 * scale)
        var noise = Bitmap(width: width, height: height)
        var random: UInt32 = 7
        for index in 0..<width * height {
            random = random &* 1_664_525 &+ 1_013_904_223
            let level = UInt8(90 + (random >> 16) % 61)
            noise.fill(PixelRect(x: index % width, y: index / width, width: 1, height: 1), [level, level, level, 255])
        }
        for text in ["Create project", "建立專案", "プロジェクト"] {
            var page = noise
            let font = NSFont.systemFont(ofSize: 17, weight: .medium)
            let outlines = try page.write(text, font, 0xFFFFFF, x: 40.3, baseline: 35, scale: scale)
            let result = try erased([outlines.pixels(grownBy: 1)], from: page, scale: scale)
            #expect(result.results == [.texture], "\(text)")
            var filled = result.page
            let brightest = (0..<width * height).map { filled.bytes[$0 * 4] }.max() ?? 255
            #expect(brightest < 185, "\(text)")

            // Nothing has happened further away.
            let around = outlines.pixels(grownBy: 8)
            filled.fill(around, [0, 0, 0, 255])
            page.fill(around, [0, 0, 0, 255])
            let isUntouched = filled == page
            #expect(isUntouched, "\(text)")
        }
    }

    @Test func treatsEachLineByItself() throws {
        let texts = ["Getting started with Aurora", "typing (quickly) jumps ahead", "最近使用的項目 gypsy"]
        let font = NSFont.systemFont(ofSize: 13)
        let blank = Bitmap(width: 520, height: 160, color: [255, 255, 255, 255])
        var page = blank, middle = blank
        var lines: [PixelRect] = []
        for (index, text) in texts.enumerated() {
            let baseline = 22 + Double(index) * 16
            let outlines = try page.write(text, font, 0x14141E, x: 10.3, baseline: baseline, scale: 2)
            lines.append(outlines.pixels(grownBy: 1))
            if index == 1 { _ = try middle.write(text, font, 0x14141E, x: 10.3, baseline: baseline, scale: 2) }
        }
        let nothing = PixelRect(x: 420, y: 4, width: 80, height: 16)
        let some = try erased([lines[2], nothing, lines[0]], from: page, scale: 2)
        let isMiddleLeft = some.page == middle
        #expect(isMiddleLeft && some.results == [.flat, .nothing, .flat])
        let look = measured(nothing, on: page, scale: 2)
        #expect(look == nil)

        let all = try erased(lines, from: page, scale: 2)
        let isBlank = all.page == blank
        #expect(isBlank && all.results == [.flat, .flat, .flat])
    }

    @Test func survivesNonsense() throws {
        var page = Bitmap(width: 120, height: 40, color: [255, 255, 255, 255])
        let font = NSFont.systemFont(ofSize: 13)
        let line = try page.write("Settings", font, 0, x: 10, baseline: 20, scale: 1).pixels()
        for scale in [0.0, -1, 100, .nan] {
            #expect(throws: CoreError.invalidArgument) { try erased([line], from: page, scale: scale) }
            let look = measured(line, on: page, scale: scale)
            #expect(look == nil, "\(scale)")
        }
        let tooFar = PixelRect(x: .max, y: 0, width: 10, height: 10)
        #expect(throws: CoreError.invalidArgument) { try erased([line, tooFar], from: page, scale: 1) }
        let look = measured(tooFar, on: page, scale: 1)
        #expect(look == nil)

        let outside = [
            PixelRect(x: 500, y: 0, width: 9, height: 9), PixelRect(x: 5, y: 5, width: 0, height: 9),
            PixelRect(x: 5, y: 5, width: 9, height: -9),
        ]
        let result = try erased(outside, from: page, scale: 1)
        let isUntouched = result.page == page
        #expect(isUntouched && result.results == [.nothing, .nothing, .nothing])
        let none = try erased([], from: page, scale: 1).results
        #expect(none.isEmpty)
    }
}

extension Bitmap {
    /// Draws with some pixels per point and the origin at the bottom, as Core Graphics does.
    fileprivate mutating func draw(scale: Double, _ body: (CGContext) -> Void) throws {
        let width = self.width, height = self.height
        try bytes.withUnsafeMutableBytes { bytes in
            let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
            let context = try #require(CGContext(
                data: bytes.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue))
            context.scaleBy(x: scale, y: scale)
            body(context)
        }
    }

    /// Writes a line the way apps do and returns the box of its outlines in pixels. The place is given in points from
    /// the upper left corner.
    fileprivate mutating func write(
        _ text: String, _ font: NSFont, _ color: UInt32, x: Double, baseline: Double, scale: Double
    ) throws -> CGRect {
        let attributes: [NSAttributedString.Key: Any] = [
            .font: font, NSAttributedString.Key(kCTForegroundColorAttributeName as String): color.color,
        ]
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes))
        let bottom = Double(height) / scale - baseline
        try draw(scale: scale) { context in
            context.setAllowsFontSmoothing(true)
            context.setShouldSmoothFonts(true)
            context.textPosition = CGPoint(x: x, y: bottom)
            CTLineDraw(line, context)
        }
        let outlines = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        let left = x + Double(outlines.minX), top = baseline - Double(outlines.maxY)
        return CGRect(
            x: left * scale, y: top * scale, width: Double(outlines.width) * scale,
            height: Double(outlines.height) * scale)
    }
}

extension CGRect {
    /// The pixels it touches, and some more on every side.
    fileprivate func pixels(grownBy growth: Int = 0) -> PixelRect {
        let box = integral
        return PixelRect(
            x: Int(box.minX) - growth, y: Int(box.minY) - growth, width: Int(box.width) + 2 * growth,
            height: Int(box.height) + 2 * growth)
    }
}

extension PixelRect {
    /// Whether no side is more than a pixel away.
    fileprivate func isClose(to other: PixelRect) -> Bool {
        let sides = [
            x - other.x, y - other.y, x + width - other.x - other.width, y + height - other.y - other.height,
        ]
        return sides.allSatisfy { abs($0) <= 1 }
    }
}

/// Colors are `0xRRGGBB`.
extension UInt32 {
    private var channels: [UInt32] { [self >> 16 & 0xFF, self >> 8 & 0xFF, self & 0xFF] }

    fileprivate var color: CGColor {
        let parts = channels.map { CGFloat($0) / 255 }
        return CGColor(srgbRed: parts[0], green: parts[1], blue: parts[2], alpha: 1)
    }

    /// Blue, green, red and alpha.
    fileprivate var pixel: [UInt8] { channels.reversed().map { UInt8($0) } + [255] }

    fileprivate func isClose(to other: UInt32) -> Bool {
        zip(channels, other.channels).allSatisfy { abs(Int($0) - Int($1)) <= 4 }
    }
}
