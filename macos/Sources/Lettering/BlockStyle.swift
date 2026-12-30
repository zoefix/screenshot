import CoreGraphics
import Foundation

/// How the text of a block was written on the screen, and how its translation will be.
public struct BlockStyle: Sendable, Equatable {
    /// The font size in points.
    public var size: CGFloat
    /// From 100 to 900, as designers count.
    public var weight: CGFloat
    public var isMonospaced: Bool
    /// Most of the original is Chinese, Japanese or Korean.
    public var isDense: Bool
    /// 0xRRGGBB, in the colors of the picture.
    public var color: UInt32
    public var alignment: BlockAlignment
    /// From one line to the next, in points. Nil when there was only one.
    public var lineHeight: CGFloat?
    /// How much further in the first line begins, in points.
    public var indent: CGFloat

    public init(
        size: CGFloat, weight: CGFloat = 400, isMonospaced: Bool = false, isDense: Bool = false, color: UInt32 = 0,
        alignment: BlockAlignment = .leading, lineHeight: CGFloat? = nil, indent: CGFloat = 0
    ) {
        self.size = size
        self.weight = weight
        self.isMonospaced = isMonospaced
        self.isDense = isDense
        self.color = color
        self.alignment = alignment
        self.lineHeight = lineHeight
        self.indent = indent
    }

    // MARK: Color

    /// Below this nobody has read the original either, so it was measured wrong. What is pale on purpose, such as the text of a
    /// button that is off, has more.
    private static let leastContrast = 1.5
    private static let goodContrast = 3.0

    /// The color of the letters, or a clearer one when it can hardly be told from what is behind.
    static func readable(_ color: UInt32, on background: UInt32) -> UInt32 {
        guard contrast(color, background) < leastContrast else { return color }
        // Further away from the background, on the side on which the letters are.
        let own: UInt32 = luminance(color) > luminance(background) ? 0xFFFFFF : 0x000000
        let target = contrast(own, background) >= goodContrast ? own : own ^ 0xFFFFFF
        for step in 1...20 {
            let mixed = mix(color, target, Double(step) / 20)
            if contrast(mixed, background) >= goodContrast { return mixed }
        }
        return target
    }

    /// As the guidelines for accessible web pages define it, from 1 to 21.
    public static func contrast(_ first: UInt32, _ second: UInt32) -> Double {
        let (light, dark) = (max(luminance(first), luminance(second)), min(luminance(first), luminance(second)))
        return (light + 0.05) / (dark + 0.05)
    }

    private static func luminance(_ color: UInt32) -> Double {
        func linear(_ shift: UInt32) -> Double {
            let value = Double(color >> shift & 0xFF) / 255
            return value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
    }

    private static func mix(_ first: UInt32, _ second: UInt32, _ share: Double) -> UInt32 {
        [16, 8, 0].reduce(0) { result, shift in
            let a = Double(first >> UInt32(shift) & 0xFF), b = Double(second >> UInt32(shift) & 0xFF)
            return result | UInt32((a + (b - a) * share).rounded()) << UInt32(shift)
        }
    }

    /// Whether two colors are the same but for the errors of measuring them.
    static func isAlike(_ first: UInt32, _ second: UInt32) -> Bool {
        [16, 8, 0].allSatisfy { shift in abs(Int(first >> UInt32(shift) & 0xFF) - Int(second >> UInt32(shift) & 0xFF)) <= 48 }
    }
}
