import CoreGraphics

extension CGRect {
    /// How much it covers.
    var content: CGFloat { width * height }

    /// The height of a line, or the width of one that runs down.
    var breadth: CGFloat { min(width, height) }

    /// Whether both have at least half of the smaller one in common.
    func isMostlyShared(with other: CGRect) -> Bool {
        let common = intersection(other).content
        return common > 0 && 2 * common >= min(content, other.content)
    }

    /// The smallest box around all of them.
    static func around(_ boxes: [CGRect]) -> CGRect { boxes.reduce(.null) { $0.union($1) } }
}
