import CoreGraphics
import Foundation
import ScreenshotCore

public nonisolated enum BlockAlignment: Sendable, Equatable { case leading, center, trailing }

/// How the text of a block was written on the screen, and how its translation will be.
public nonisolated struct BlockStyle: Sendable, Equatable {
    /// The font size in points.
    public var size: CGFloat
    /// From 100 to 900, as designers count.
    public var weight: CGFloat
    public var isMonospaced: Bool
    /// 0xRRGGBB
    public var color: UInt32
    public var alignment: BlockAlignment
    /// From one baseline to the next, in points. Nil when there was only one line.
    public var lineHeight: CGFloat?

    public init(
        size: CGFloat, weight: CGFloat = 400, isMonospaced: Bool = false, color: UInt32 = 0, alignment: BlockAlignment = .leading, lineHeight: CGFloat? = nil
    ) {
        self.size = size
        self.weight = weight
        self.isMonospaced = isMonospaced
        self.color = color
        self.alignment = alignment
        self.lineHeight = lineHeight
    }

    /// Capital letters of the system's font are this high compared with its size, and characters of Chinese, Japanese and
    /// Korean fonts that high.
    private static let capitals: CGFloat = 0.705
    private static let dense: CGFloat = 0.92

    /// Out of what the lines of a block look like. `lines` are their boxes in points, and `scale` the pixels of a point.
    public init?(_ looks: [TextLook], lines: [CGRect], isDense: Bool, scale: CGFloat, container: CGRect?) {
        guard let look = looks.max(by: { $0.ink.width < $1.ink.width }), !lines.isEmpty else { return nil }
        let heights = looks.map(\.height).sorted(), height = CGFloat(heights[heights.count / 2]) / scale
        let exact = height / (isDense ? Self.dense : Self.capitals)
        // Designers use whole and half points.
        size = min(max((exact * 2).rounded() / 2, 6), 400)
        weight = CGFloat(look.weight)
        isMonospaced = looks.allSatisfy(\.isMonospaced)
        color = Self.readable(look.color, on: look.background)
        alignment = Self.alignment(of: lines, in: container)
        let steps = zip(lines, lines.dropFirst()).map { $1.midY - $0.midY }.filter { $0 > 0 }.sorted()
        lineHeight = steps.isEmpty ? nil : steps[steps.count / 2]
    }

    // MARK: Alignment

    /// The edge along which the lines begin, end or balance. A single line is centered when it lies in the middle of what
    /// is around it, as on a button.
    static func alignment(of lines: [CGRect], in container: CGRect?) -> BlockAlignment {
        guard let first = lines.first else { return .leading }
        guard lines.count > 1 else {
            guard let container, container.width < 6 * first.width else { return .leading }
            let left = first.minX - container.minX, right = container.maxX - first.maxX
            guard left > 0, right > 0 else { return .leading }
            if abs(left - right) <= max(2, 0.06 * container.width) { return .center }
            return right < 0.25 * left ? .trailing : .leading
        }
        func spread(_ edge: (CGRect) -> CGFloat) -> CGFloat {
            let places = lines.map(edge)
            return places.max()! - places.min()!
        }
        let left = spread(\.minX), center = spread(\.midX), right = spread(\.maxX), slack = max(1.5, 0.02 * lines.map(\.width).max()!)
        if left <= slack || left <= min(center, right) { return .leading }
        return center <= right ? .center : .trailing
    }

    // MARK: Color

    /// The color of the letters, or a clearer shade of it when it can hardly be told from what is behind.
    static func readable(_ color: UInt32, on background: UInt32) -> UInt32 {
        guard contrast(color, background) < 4.5 else { return color }
        let target: UInt32 = luminance(background) > 0.18 ? 0x000000 : 0xFFFFFF
        for step in 1...20 {
            let mixed = mix(color, target, Double(step) / 20)
            if contrast(mixed, background) >= 4.5 { return mixed }
        }
        return target
    }

    /// As the guidelines for accessible web pages define it, from 1 to 21.
    static func contrast(_ first: UInt32, _ second: UInt32) -> Double {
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
}
