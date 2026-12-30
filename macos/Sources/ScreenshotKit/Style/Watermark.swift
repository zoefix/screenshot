import CoreGraphics
import CoreText
import Foundation
import ScreenshotCore

/// A line of text on the backdrop, in the middle between the image and the lower edge, and never on the image itself. Whoever shows
/// or writes one asks here, so that it is the same in files, movies and previews.
public struct Watermark: Sendable, Equatable {
    /// In characters.
    public static let longest = 60

    /// Of the font, in points.
    private static let largest = 13.0, smallest = 7.0
    /// Of the height of the strip that the text stands in.
    private static let share = 0.36
    private static let opacity = 0.7
    /// As a trait of a font: 0 is regular, 0.3 semibold.
    private static let medium = 0.23

    public let text: String
    /// Of the font, in points.
    public let size: Double
    /// White or black, whichever is easier to read there.
    public let isWhite: Bool
    /// Where the line is on the canvas, in pixels.
    public let area: PixelRect
    /// Where the first letter stands, in pixels from the lower left corner of the area.
    private let start: CGPoint
    /// The text is cut off where it is longer than this many points.
    private let room: Double
    private let scale: Double

    /// Nil when there is no room for it. `look` is what else there is around an image of this size in pixels.
    public init?(_ text: String, on look: Look, around content: (width: Int, height: Int)) {
        guard let canvas = try? PixelCore.size(contentWidth: content.width, contentHeight: content.height, look: look) else { return nil }
        let scale = look.scale, edge = Int((look.paddingTop * scale).rounded()) + content.height, strip = canvas.height - edge
        guard var size = Self.size(in: Double(strip) / scale) else { return nil }
        // On both sides there is as much air as a letter is high.
        let room = Double(canvas.width) / scale - 2 * size
        while size > Self.smallest, let line = Self.line(text, size), Self.width(of: line) > room {
            size = max(size * min(room / Self.width(of: line), 0.98), Self.smallest)
        }
        guard let line = Self.line(text, size, room: room) else { return nil }

        var ascent: CGFloat = 0, descent: CGFloat = 0
        let width = CTLineGetTypographicBounds(line, &ascent, &descent, nil) * scale
        // Some letters reach further than their font says.
        let reach = CTLineGetBoundsWithOptions(line, .includeLanguageExtents)
        guard width > 0, !reach.isNull, !reach.isInfinite else { return nil }
        // Letters stand on whole pixels.
        let begin = ((Double(canvas.width) - width) / 2).rounded()
        let base = (Double(edge) + (Double(strip) + Double(ascent - descent) * scale) / 2).rounded()
        let left = max(Int(begin + (Double(reach.minX) * scale).rounded(.down)) - 1, 0)
        let right = min(Int(begin + (Double(reach.maxX) * scale).rounded(.up)) + 1, canvas.width)
        let top = max(Int(base - (Double(reach.maxY) * scale).rounded(.up)), edge)
        let bottom = min(Int(base - (Double(reach.minY) * scale).rounded(.down)), canvas.height)
        guard left < right, top < bottom else { return nil }

        self.text = text
        self.size = size
        self.room = room
        self.scale = scale
        area = PixelRect(x: left, y: top, width: right - left, height: bottom - top)
        start = CGPoint(x: begin - Double(left), y: Double(bottom) - base)
        let ground = look.ground(behind: area, on: canvas)
        isWhite = Self.contrast(of: 1, on: ground) >= Self.contrast(of: 0, on: ground)
    }

    /// One line of what the user has typed, and not too much of it. Nil when nothing is left.
    public static func cleaned(_ typed: String) -> String? {
        let line = typed.split(whereSeparator: \.isNewline).joined(separator: " ").trimmingCharacters(in: .whitespaces)
        return line.isEmpty ? nil : String(line.prefix(longest))
    }

    /// Of the font in a strip of this height, both in points. Nil where nobody could read it any more.
    public static func size(in strip: Double) -> Double? {
        let size = min(largest, strip * share)
        return size >= smallest ? size : nil
    }

    /// The line on nothing, as large as its area.
    public func picture() -> Bitmap? {
        guard let line = Self.line(text, size, room: room), let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
              let picture = Bitmap(width: area.width, height: area.height, colorSpace: sRGB) else { return nil }
        let isDrawn = picture.write { bytes, stride -> Bool in
            guard let context = CGContext(
                data: bytes, width: area.width, height: area.height, bitsPerComponent: 8, bytesPerRow: stride, space: sRGB,
                bitmapInfo: Bitmap.info.rawValue) else { return false }
            context.clear(CGRect(x: 0, y: 0, width: area.width, height: area.height))
            context.setShouldSmoothFonts(false)
            context.setFillColor(gray: isWhite ? 1 : 0, alpha: 1)
            // Letters that touch each other must not be darker there, and emoji let as much through as everything else.
            context.setAlpha(Self.opacity)
            context.beginTransparencyLayer(auxiliaryInfo: nil)
            context.translateBy(x: start.x, y: start.y)
            context.scaleBy(x: scale, y: scale)
            context.textMatrix = .identity
            context.textPosition = .zero
            CTLineDraw(line, context)
            context.endTransparencyLayer()
            context.flush()
            return true
        }
        return isDrawn ? picture : nil
    }

    // MARK: Text

    /// Cut off when it is longer than the room. Nil when there is not even room for the dots that say so.
    private static func line(_ text: String, _ size: Double, room: Double = .infinity) -> CTLine? {
        guard let font = font(size) else { return nil }
        let attributes: [CFString: Any] = [kCTFontAttributeName: font, kCTForegroundColorFromContextAttributeName: true]
        func set(_ text: String) -> CTLine? {
            CFAttributedStringCreate(nil, text as CFString, attributes as CFDictionary).map { CTLineCreateWithAttributedString($0) }
        }
        guard let line = set(text) else { return nil }
        return width(of: line) <= room ? line : CTLineCreateTruncatedLine(line, room, .end, set("…"))
    }

    private static func width(of line: CTLine) -> Double { CTLineGetTypographicBounds(line, nil, nil, nil) }

    /// That of the system.
    static func font(_ size: Double) -> CTFont? {
        guard let regular = CTFontCreateUIFontForLanguage(.system, size, nil) else { return nil }
        let traits: [CFString: Any] = [kCTFontWeightTrait: medium], attributes: [CFString: Any] = [kCTFontTraitsAttribute: traits]
        return CTFontCreateCopyWithAttributes(regular, size, nil, CTFontDescriptorCreateWithAttributes(attributes as CFDictionary))
    }

    // MARK: Color

    /// Of letters in this shade with what is behind them, as the guidelines for accessible content count it.
    private static func contrast(of shade: Double, on ground: SIMD3<Double>) -> Double {
        let ink = SIMD3<Double>(repeating: shade * opacity), rest = 1 - opacity
        let letters = luminance(ground * rest + ink), paper = luminance(ground)
        return (max(letters, paper) + 0.05) / (min(letters, paper) + 0.05)
    }

    private static func luminance(_ color: SIMD3<Double>) -> Double {
        func linear(_ value: Double) -> Double { value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(color.x) + 0.7152 * linear(color.y) + 0.0722 * linear(color.z)
    }
}

extension Look {
    /// Calls `body` with this look and the line of text on it, if there is one and room for it. `content` is the size of the image in
    /// pixels.
    public func withWatermark<Result>(
        _ text: String?, around content: (width: Int, height: Int), _ body: (Look) throws -> Result
    ) rethrows -> Result {
        guard let text, let line = Watermark(text, on: self, around: content), let picture = line.picture() else { return try body(self) }
        return try picture.read { image in
            var look = self
            look.stamp = Stamp(image: image, left: line.area.x, top: line.area.y)
            return try body(look)
        }
    }
}
