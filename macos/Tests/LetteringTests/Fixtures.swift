import AppKit
import CoreText
import ScreenshotCore
import Testing
@testable import Lettering

/// A sheet of paper with text on it, written the way apps do.
struct Sheet {
    let scale: CGFloat
    private let context: CGContext

    /// Measures are in points, and colors `0xRRGGBB`.
    init(width: CGFloat, height: CGFloat, scale: CGFloat = 2, paper: UInt32 = 0xFFFFFF) throws {
        self.scale = scale
        let columns = Int(width * scale), rows = Int(height * scale), space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        context = try #require(CGContext(
            data: nil, width: columns, height: rows, bitsPerComponent: 8, bytesPerRow: columns * 4, space: space,
            bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue))
        context.setAllowsFontSmoothing(true)
        context.setShouldSmoothFonts(true)
        context.setFillColor(Self.color(paper))
        context.fill(CGRect(x: 0, y: 0, width: columns, height: rows))
        // Points, y growing down.
        context.translateBy(x: 0, y: CGFloat(rows))
        context.scaleBy(x: scale, y: -scale)
    }

    private static func color(_ value: UInt32) -> CGColor {
        CGColor(
            srgbRed: CGFloat(value >> 16 & 0xFF) / 255, green: CGFloat(value >> 8 & 0xFF) / 255, blue: CGFloat(value & 0xFF) / 255, alpha: 1)
    }

    /// Returns the box around the outlines.
    @discardableResult
    func write(
        _ text: String, x: CGFloat, baseline: CGFloat, size: CGFloat, weight: NSFont.Weight = .regular, color: UInt32 = 0x1C1C1E,
        language: String = "en"
    ) -> CGRect {
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
            .font: NSFont.systemFont(ofSize: size, weight: weight),
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): Self.color(color),
            NSAttributedString.Key(kCTLanguageAttributeName as String): language,
        ]))
        context.saveGState()
        context.translateBy(x: x, y: baseline)
        context.scaleBy(x: 1, y: -1)
        context.textMatrix = .identity
        context.textPosition = .zero
        CTLineDraw(line, context)
        context.restoreGState()
        let box = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        return CGRect(x: x + box.minX, y: baseline - box.maxY, width: box.width, height: box.height)
    }

    func draw(_ typeset: Typeset) { typeset.draw(in: context) }

    /// What the core sees in a box.
    func look(_ box: CGRect, isDense: Bool) throws -> TextLook? {
        context.flush()
        let pixels = CGRect(x: box.minX * scale, y: box.minY * scale, width: box.width * scale, height: box.height * scale).integral
        let data = try #require(context.data)
        let image = PixelImage(data: UnsafeRawPointer(data), width: context.width, height: context.height, stride: context.bytesPerRow)
        return TextEraser.look(
            of: PixelRect(x: Int(pixels.minX), y: Int(pixels.minY), width: Int(pixels.width), height: Int(pixels.height)), in: image,
            scale: Double(scale), isDense: isDense)
    }

    /// A block with a single line, measured as if it had been read.
    func measured(_ text: String, _ box: CGRect, language: String, isDense: Bool) throws -> MeasuredBlock? {
        let look = try look(box, isDense: isDense)
        return MeasuredBlock(text, language: language, looks: [look], boxes: [box], isDense: isDense, isVertical: false, scale: scale)
    }

    /// Whether anything dark is in a row or a column of pixels.
    func isDark(row: Int) throws -> Bool { try (0..<context.width).contains { try isDark($0, row) } }
    func isDark(column: Int) throws -> Bool { try (0..<context.height).contains { try isDark(column, $0) } }

    private func isDark(_ x: Int, _ y: Int) throws -> Bool {
        context.flush()
        return try #require(context.data).load(fromByteOffset: y * context.bytesPerRow + x * 4, as: UInt32.self) & 0xFF < 128
    }

    var rows: Range<Int> { 0..<context.height }
    var columns: Range<Int> { 0..<context.width }
}

extension BlockPlace {
    /// The middle of the first line is that of the area, unless there are several.
    init(_ area: CGRect, room: CGRect? = nil, middle: CGFloat? = nil, isCentered: Bool = false) {
        let room = room ?? area
        self.init(area: area, room: room, depth: room.maxY, middle: middle ?? area.midY, isCentered: isCentered)
    }
}

extension Typesetter {
    /// On a sharp display.
    static func set(_ text: String, _ language: String, _ style: BlockStyle, _ place: BlockPlace) -> Typeset {
        set(text, language: language, style: style, place: place, scale: 2)
    }
}
