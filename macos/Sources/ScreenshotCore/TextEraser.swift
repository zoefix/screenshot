import CScreenshotCore

/// What a line of text on the screen looks like. Colors are `0xRRGGBB`.
public struct TextLook: Sendable, Equatable {
    /// Of the letters, as they were drawn and not as thin strokes appear.
    public var color: UInt32
    /// Behind the letters, on average.
    public var background: UInt32
    /// Of a font that looks like it: 400 is regular, 500 medium, 600 semibold, 700 bold.
    public var weight: Double
    /// Of capital letters, or of the whole character in Chinese, Japanese and Korean, in pixels.
    public var height: Double
    public var isMonospaced: Bool
    /// The smallest box around everything that is drawn there.
    public var ink: PixelRect

    public init(
        color: UInt32, background: UInt32, weight: Double, height: Double, isMonospaced: Bool, ink: PixelRect
    ) {
        self.color = color
        self.background = background
        self.weight = weight
        self.height = height
        self.isMonospaced = isMonospaced
        self.ink = ink
    }
}

/// Measures the text on a picture of the screen, and takes it off. Lines are the boxes that reading the text has found.
/// They may be a little too large, too small or off. `scale` is the number of pixels per point.
public enum TextEraser {
    /// What was behind a line.
    public enum Result: Sendable {
        /// There was no text to be seen, and nothing has changed.
        case nothing
        case flat
        /// Colors that change evenly.
        case gradient
        /// A photo or a pattern, which had to be made up.
        case texture
    }

    /// Nil when there is no text to be seen in the box. `isDense` says that most of the line is Chinese, Japanese or
    /// Korean.
    public static func look(of line: PixelRect, in image: PixelImage, scale: Double, isDense: Bool) -> TextLook? {
        guard let line = line.core else { return nil }
        var image = image.core, look = ScTextLook()
        guard sc_text_look(&image, line, scale, isDense, &look) else { return nil }
        let ink = PixelRect(
            x: Int(look.ink.x), y: Int(look.ink.y), width: Int(look.ink.width), height: Int(look.ink.height))
        return TextLook(
            color: look.color, background: look.background, weight: look.weight, height: look.height,
            isMonospaced: look.is_monospaced, ink: ink)
    }

    /// Replaces the letters in all of the boxes by what seems to be behind them, and says for each box what that was.
    /// Lines under the text that are part of the page, borders and icons stay. Lines close to each other belong into
    /// the same call. Keeps several processor cores busy.
    public static func erase(
        _ lines: [PixelRect], from pixels: UnsafeMutableRawPointer, width: Int, height: Int, stride: Int, scale: Double
    ) throws -> [Result] {
        let boxes = try lines.map { (line: PixelRect) throws -> ScRect in
            guard let box = line.core else { throw CoreError.invalidArgument }
            return box
        }
        var image = ScImageMut(
            data: pixels.assumingMemoryBound(to: UInt8.self), width: width, height: height, stride: stride)
        var results = [Int32](repeating: SC_ERASED_NOTHING, count: boxes.count)
        try CoreError.check(sc_erase_text(&image, boxes, boxes.count, scale, &results))
        return results.map { Result(core: $0) }
    }
}

extension TextEraser.Result {
    fileprivate init(core: Int32) {
        switch core {
        case SC_ERASED_FLAT: self = .flat
        case SC_ERASED_GRADIENT: self = .gradient
        case SC_ERASED_TEXTURE: self = .texture
        default: self = .nothing
        }
    }
}

extension PixelRect {
    /// Nil when a number is too large for the core, which would otherwise be asked about another box.
    fileprivate var core: ScRect? {
        guard let left = Int32(exactly: x), let top = Int32(exactly: y),
              let columns = Int32(exactly: width), let rows = Int32(exactly: height)
        else { return nil }
        return ScRect(x: left, y: top, width: columns, height: rows)
    }
}
