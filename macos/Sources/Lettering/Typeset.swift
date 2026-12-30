import CoreGraphics
import CoreText

/// The lines of a translation, ready to be drawn where the original was.
public struct Typeset: @unchecked Sendable {
    /// Core Text's lines never change.
    let lines: [(line: CTLine, origin: CGPoint)]
    /// The lines run down.
    let isVertical: Bool
    /// Around all lines, in points, y growing down.
    public let frame: CGRect
    /// Around everything that is drawn. Letters may reach beyond their lines.
    public let ink: CGRect
    /// The font size in the end.
    public let size: CGFloat
    /// Not everything found room.
    public let isTruncated: Bool

    /// The context is in the same coordinates as the frame, y growing down.
    public func draw(in context: CGContext) {
        for (line, origin) in lines {
            context.saveGState()
            // Letters stand upright on their line. In a column their tops are on the right.
            context.concatenate(
                isVertical
                    ? CGAffineTransform(a: 0, b: 1, c: 1, d: 0, tx: origin.x, ty: origin.y)
                    : CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: origin.x, ty: origin.y))
            context.textMatrix = .identity
            context.textPosition = .zero
            CTLineDraw(line, context)
            context.restoreGState()
        }
    }
}
