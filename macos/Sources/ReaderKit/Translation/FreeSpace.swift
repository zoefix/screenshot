import CoreGraphics
import ScreenshotCore

/// Looks for icons, borders and switches beside a text and below it. A longer translation must not run into them, and nobody but the
/// pixels knows about them. All places are in pixels of the picture.
struct FreeSpace {
    /// Neighbors that differ by more levels than this do not belong to the same background.
    private static let smooth = 14
    /// How many lines of pixels tell on each side what the background is like.
    private static let sample = 4

    let image: PixelImage
    /// Pixels per point.
    let scale: Double

    /// Around the text as far as there is nothing but background, on the left, on the right and below. Looks no further than `limits`.
    func clearing(around text: PixelRect, limits: CGRect) -> CGRect {
        let (left, right, top, bottom) = (text.x, text.x + text.width, text.y, text.y + text.height)
        guard left >= 0, top >= 0, right <= image.width, bottom <= image.height, left < right, top < bottom else { return limits }
        // Soft edges belong to the letters. Something stays free in front of whatever is there.
        let edge = Int((1.5 * scale).rounded(.up)), gap = Int((4 * scale).rounded())
        let farLeft = max(Int(limits.minX), 0), farRight = min(Int(limits.maxX), image.width), farDown = min(Int(limits.maxY), image.height)
        let before = stride(from: left - edge, through: farLeft, by: -1), after = stride(from: right + edge, to: farRight, by: 1)
        let below = stride(from: bottom + edge, to: farDown, by: 1)
        func endsBefore(_ x: Int) -> Bool { (top..<bottom).contains { differs(x, $0, x + 1, $0) } }
        func endsAfter(_ x: Int) -> Bool { (top..<bottom).contains { differs(x, $0, x - 1, $0) } }
        func endsBelow(_ y: Int) -> Bool { (left..<right).contains { differs($0, y, $0, y - 1) } }

        // On a photo there are borders everywhere, so they mean nothing.
        let restless = before.prefix(Self.sample).count(where: endsBefore) + after.prefix(Self.sample).count(where: endsAfter)
            + below.prefix(Self.sample).count(where: endsBelow)
        guard restless < 3 * Self.sample / 2 else { return limits }
        let start = before.first(where: endsBefore).map { min($0 + 1 + gap, left) } ?? min(farLeft, left)
        let end = after.first(where: endsAfter).map { max($0 - gap, right) } ?? farRight
        let floor = below.first(where: endsBelow).map { max($0 - gap, bottom) } ?? farDown
        return CGRect(x: start, y: top, width: max(end, right) - start, height: max(floor, bottom) - top)
    }

    private func differs(_ x: Int, _ y: Int, _ otherX: Int, _ otherY: Int) -> Bool {
        let pixel = pixel(x, y), other = self.pixel(otherX, otherY)
        guard pixel != other else { return false }
        return [0, 8, 16].contains { (shift: UInt32) in abs(Int(pixel >> shift & 0xFF) - Int(other >> shift & 0xFF)) > Self.smooth }
    }

    private func pixel(_ x: Int, _ y: Int) -> UInt32 { image.data.load(fromByteOffset: y * image.stride + x * 4, as: UInt32.self) }
}
