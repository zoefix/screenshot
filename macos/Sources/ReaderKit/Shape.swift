import Accelerate
import CoreGraphics
import CoreText
import Synchronization

/// The ink of a character, without its color and its contrast.
struct Shape: Sendable {
    /// Of the square around it, in pixels.
    static let side = 24

    /// The font of the system for a language.
    struct Substitute {
        let type: CTFontUIFontType
        let language: String
    }

    /// The kinds of fonts that people read: with even strokes, thin and thick, printed, and written. The strokes of some
    /// characters are different in Taiwan and in mainland China. Not every Mac has all of these fonts, but instead of the
    /// first ones, the font of the system is just as good.
    private static let fonts: [(name: String, substitute: Substitute?)] = [
        ("PingFangTC-Regular", Substitute(type: .system, language: "zh-Hant")),
        ("PingFangTC-Semibold", Substitute(type: .emphasizedSystem, language: "zh-Hant")),
        ("PingFangSC-Regular", Substitute(type: .system, language: "zh-Hans")),
        ("PingFangSC-Semibold", Substitute(type: .emphasizedSystem, language: "zh-Hans")),
        ("STSongti-TC-Regular", nil), ("STKaitiTC-Regular", nil),
    ]

    /// Two shapes that are so much alike are the same.
    private static let same: Float = 0.99
    private static let known = Mutex<[Character: [Shape]]>([:])

    private let values: [Float]

    /// The square at a place in a larger picture. Nil when it is empty.
    init?(_ ink: [Float], x: Int, y: Int, width: Int) {
        let count = Self.side * Self.side
        var values = [Float](unsafeUninitializedCapacity: count) { square, filled in
            for row in 0..<Self.side {
                for column in 0..<Self.side { square[row * Self.side + column] = ink[(y + row) * width + x + column] }
            }
            filled = count
        }
        vDSP.add(-vDSP.mean(values), values, result: &values)
        let length = vDSP.sumOfSquares(values).squareRoot()
        guard length > 1 else { return nil }
        vDSP.divide(values, length, result: &values)
        self.values = values
    }

    private init?(_ character: Character, font: CTFont) {
        let attributes = [kCTFontAttributeName: font, kCTForegroundColorAttributeName: CGColor(gray: 1, alpha: 1)] as CFDictionary
        guard let text = CFAttributedStringCreate(nil, String(character) as CFString, attributes) else { return nil }
        let line = CTLineCreateWithAttributedString(text), bounds = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        let ink = Self.ink(width: Self.side, height: Self.side) { context in
            context.textPosition = CGPoint(x: CGFloat(Self.side) / 2 - bounds.midX, y: CGFloat(Self.side) / 2 - bounds.midY)
            CTLineDraw(line, context)
        }
        guard let ink else { return nil }
        self.init(ink, x: 0, y: 0, width: Self.side)
    }

    /// How a character looks, once for each kind of font in which it looks different.
    static func shapes(of character: Character) -> [Shape] {
        known.withLock { known in
            if let shapes = known[character] { return shapes }
            var shapes: [Shape] = []
            for (name, substitute) in fonts {
                guard let font = font(named: name, or: substitute), let shape = Shape(character, font: font) else { continue }
                if !shapes.contains(where: { $0.likeness(to: shape) > same }) { shapes.append(shape) }
            }
            known[character] = shapes
            return shapes
        }
    }

    /// Nil when there is none. Asked for in the usual way, a font that is missing would be downloaded by the system, and
    /// everything would wait for that.
    static func font(named name: String, or substitute: Substitute? = nil) -> CTFont? {
        let size = CGFloat(side)
        let font = CTFontCreateWithNameAndOptions(name as CFString, size, nil, [.preventAutoDownload, .preventAutoActivation])
        if CTFontCopyPostScriptName(font) as String == name { return font }
        return substitute.flatMap { CTFontCreateUIFontForLanguage($0.type, size, $0.language as CFString) }
    }

    /// 1 for the same shape, and 0 for one that has nothing to do with it. Dark on light is the same as light on dark.
    func likeness(to other: Shape) -> Float { abs(vDSP.dot(values, other.values)) }

    /// How bright the pixels are of what somebody draws, row by row from the top.
    static func ink(width: Int, height: Int, _ draw: (CGContext) -> Void) -> [Float]? {
        var bytes = [UInt8](repeating: 0, count: width * height)
        let isDrawn = bytes.withUnsafeMutableBytes { bytes in
            guard let context = CGContext(
                data: bytes.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width,
                space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
            draw(context)
            context.flush()
            return true
        }
        return isDrawn ? vDSP.divide(vDSP.integerToFloatingPoint(bytes, floatingPointType: Float.self), 255) : nil
    }
}
