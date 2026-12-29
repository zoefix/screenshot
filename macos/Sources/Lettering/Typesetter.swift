import CoreGraphics
import CoreText
import Foundation

/// The lines of a translation, ready to be drawn where the original was.
public nonisolated struct Typeset: @unchecked Sendable {
    /// Core Text's lines never change.
    fileprivate let lines: [(line: CTLine, origin: CGPoint)]
    /// Around all lines, in points, y growing down.
    public let frame: CGRect
    /// The font size in the end.
    public let size: CGFloat
    /// Not everything found room.
    public let isTruncated: Bool

    /// The context is in the same coordinates as the frame, y growing down.
    public func draw(in context: CGContext) {
        context.saveGState()
        defer { context.restoreGState() }
        context.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
        for (line, origin) in lines {
            context.textPosition = origin
            CTLineDraw(line, context)
        }
    }
}

/// Finds the best way to write a translation into the place of the original: as large as that was, and only if there is no
/// other way with less air between the lines, smaller, or cut off.
public nonisolated enum Typesetter {
    private static let smallestShare: CGFloat = 0.8
    private static let smallestSize: CGFloat = 10
    /// Lines are this far apart, compared with the size of the font, when the original had only one of them. Dense scripts
    /// need more air.
    private static let usual: (latin: CGFloat, dense: CGFloat) = (1.28, 1.42)
    private static let tightest: (latin: CGFloat, dense: CGFloat) = (1.12, 1.2)

    /// `area` is the box of the original, `room` how far the translation may reach.
    public static func set(_ text: String, language: String, style: BlockStyle, area: CGRect, room: CGRect) -> Typeset {
        let isDense = LetteredText.isDense(language), least = min(style.size, max(style.size * smallestShare, smallestSize))
        let normal = isDense ? usual.dense : usual.latin, tight = isDense ? tightest.dense : tightest.latin
        // The lines of the original show how much air there is, as long as it is enough for the new script.
        let air = max(style.lineHeight.map { $0 / style.size } ?? normal, tight)
        var size = style.size
        while true {
            for spacing in [air, min(air, normal), tight] {
                if let typeset = fit(text, language, style, size, spacing, area, room, isLast: false) { return typeset }
            }
            guard size > least else { break }
            size = max(size - 0.5, least)
        }
        return fit(text, language, style, least, tight, area, room, isLast: true)!
    }

    /// About how many characters fit into the room at full size, so that a model can keep to it.
    public static func capacity(of room: CGRect, language: String, style: BlockStyle) -> Int {
        let isDense = LetteredText.isDense(language), width = style.size * (isDense ? 1 : style.isMonospaced ? 0.61 : 0.52)
        let height = style.lineHeight ?? style.size * (isDense ? usual.dense : usual.latin)
        let lines = max(1, Int((room.height + height - style.size) / height))
        return max(1, lines * Int(room.width / width))
    }

    /// Nil when it does not fit. The last attempt always does, because it leaves out what is too much.
    private static func fit(
        _ text: String, _ language: String, _ style: BlockStyle, _ size: CGFloat, _ spacing: CGFloat, _ area: CGRect, _ room: CGRect, isLast: Bool
    ) -> Typeset? {
        let lettered = LetteredText.make(text, language: language, style: style, size: size), distance = size * spacing
        let font = LetteredText.font(size: size, weight: style.weight, isMonospaced: style.isMonospaced)
        // The first line keeps the height of the original, so that the baselines agree.
        let most = max(1, Int(((room.height - size * 1.1) / distance).rounded(.down)) + 1)
        let typesetter = CTTypesetterCreateWithAttributedString(lettered), length = lettered.length
        // A paragraph keeps the width it had. It gets wider only when there are too many lines otherwise.
        let widths = area.width < room.width && style.lineHeight != nil ? [area.width + 1, room.width] : [room.width]
        for width in widths {
            var lines: [CTLine] = [], start = 0, isTruncated = false
            while start < length, lines.count < most {
                let count = max(CTTypesetterSuggestLineBreak(typesetter, start, Double(width)), 1), isEnd = start + count >= length
                if lines.count == most - 1, !isEnd {
                    guard isLast else { break }
                    let rest = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: length - start))
                    let dots = CTLineCreateWithAttributedString(LetteredText.make("…", language: language, style: style, size: size))
                    lines.append(CTLineCreateTruncatedLine(rest, Double(width), .end, dots) ?? rest)
                    (start, isTruncated) = (length, true)
                } else {
                    lines.append(CTTypesetterCreateLine(typesetter, CFRange(location: start, length: count)))
                    start += count
                }
            }
            // A single word may be wider than everything.
            let isWide = lines.contains { CTLineGetTypographicBounds($0, nil, nil, nil) - CTLineGetTrailingWhitespaceWidth($0) > Double(width) + 0.5 }
            guard start >= length, !isWide || isLast else { continue }
            return place(lines, font.capHeight, size, distance, style.alignment, area, room, isTruncated)
        }
        return nil
    }

    private static func place(
        _ lines: [CTLine], _ capHeight: CGFloat, _ size: CGFloat, _ distance: CGFloat, _ alignment: BlockAlignment, _ area: CGRect, _ room: CGRect,
        _ isTruncated: Bool
    ) -> Typeset {
        // One line stays in the middle of the line it replaces. Several begin where the original did.
        let total = CGFloat(lines.count - 1) * distance
        let top = lines.count == 1 || total + size * 1.2 <= area.height ? area.midY - total / 2 : area.minY + size * 0.6
        let limit = max(room.maxY - total - size * 0.5, area.minY + size * 0.4)
        var baseline = min(top, limit) + capHeight / 2
        var placed: [(line: CTLine, origin: CGPoint)] = [], frame = CGRect.null
        for line in lines {
            var ascent: CGFloat = 0, descent: CGFloat = 0
            let width = CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, nil) - CTLineGetTrailingWhitespaceWidth(line))
            let x = switch alignment {
            case .leading: area.minX
            case .center: area.midX - width / 2
            case .trailing: area.maxX - width
            }
            let left = min(max(x, room.minX), max(room.maxX - width, room.minX))
            placed.append((line, CGPoint(x: left, y: baseline)))
            frame = frame.union(CGRect(x: left, y: baseline - ascent, width: width, height: ascent + descent))
            baseline += distance
        }
        return Typeset(lines: placed, frame: frame, size: size, isTruncated: isTruncated)
    }
}
