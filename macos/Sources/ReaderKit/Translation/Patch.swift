import CoreGraphics
import ScreenshotCore

/// The pixels of a block that are different once its letters are gone, and nothing else. Neighbors and everything between them stay
/// out of it, however close they are.
struct Patch: Sendable, Equatable {
    /// Pixels beside each other. Places are in pixels of the region.
    struct Stretch: Sendable, Equatable {
        let x: Int
        let y: Int
        var count: Int
    }

    /// A line of another block whose letters are gone as well, or something that stays.
    struct Neighbor {
        let box: PixelRect
        /// It gets the pixels that are equally close to both.
        let isEarlier: Bool
    }

    private(set) var stretches: [Stretch] = []
    /// Opaque, of all stretches one after the other.
    private(set) var colors: [UInt32] = []
    /// Around all of them. Null when nothing has changed.
    private(set) var area = CGRect.null

    /// Compares a part of the region, which begins at `origin`, with what is left of it. `lines` are those of the block, in pixels of
    /// the part. Each pixel belongs to the closest line.
    init(
        of lines: [PixelRect], beside neighbors: [Neighbor], in original: PixelImage, without letters: PixelImage, origin: (x: Int, y: Int),
        scale: Double
    ) {
        let reach = lines.map { Self.reach(of: $0, scale: scale) }.max() ?? 0
        let box = lines.reduce(CGRect.null) { $0.union(CGRect($1)) }.insetBy(dx: -CGFloat(reach), dy: -CGFloat(reach))
        let part = PixelRect(around: box, in: CGRect(x: 0, y: 0, width: original.width, height: original.height))
        for y in part.y..<part.bottom {
            let own = lines.filter { $0.isNear(y, reach) }, others = neighbors.filter { $0.box.isNear(y, reach) }
            guard !own.isEmpty else { continue }
            let before = original.data + y * original.stride, after = letters.data + y * letters.stride
            for x in part.x..<part.right {
                let color = after.load(fromByteOffset: x * 4, as: UInt32.self)
                guard color != before.load(fromByteOffset: x * 4, as: UInt32.self) else { continue }
                let distance = own.reduce(Int.max) { min($0, $1.distance(x, y)) }
                let isForeign = others.contains { other in
                    let theirs = other.box.distance(x, y)
                    return theirs < distance || (theirs == distance && other.isEarlier)
                }
                if !isForeign, distance <= reach * reach { append(color.opaque, x: origin.x + x, y: origin.y + y) }
            }
        }
        area = stretches.reduce(CGRect.null) { $0.union(CGRect(x: $1.x, y: $1.y, width: $1.count, height: 1)) }
    }

    /// Finds where a line begins behind a mark that is as close to it as a letter. By the box of its first character a line may begin a little
    /// too late, but never within the mark. So on the way from there to the mark, the gap is where the fewest pixels are different.
    static func divided(
        _ line: PixelRect, from mark: PixelRect, in original: PixelImage, without letters: PixelImage
    ) -> (line: PixelRect, mark: PixelRect) {
        func changes(in column: Int) -> Int {
            (line.y..<line.bottom).count { original.color(x: column, y: $0) != letters.color(x: column, y: $0) }
        }
        let farthest = max(line.x - max(line.height / 4, 3), mark.x)
        guard let gap = stride(from: line.x, through: farthest, by: -1).min(by: { changes(in: $0) < changes(in: $1) }) else { return (line, mark) }
        return (
            PixelRect(x: gap, y: line.y, width: line.right - gap, height: line.height),
            PixelRect(x: mark.x, y: mark.y, width: gap - mark.x, height: mark.height))
    }

    /// Light and shadows of letters end within this distance of their line.
    static func reach(of line: PixelRect, scale: Double) -> Int {
        let size = line.width * 8 >= line.height ? line.height : line.width * 3 / 2
        return max(size, Int((8 * scale).rounded(.up))) * 3 / 2 + 4
    }

    private mutating func append(_ color: UInt32, x: Int, y: Int) {
        colors.append(color)
        if let last = stretches.last, last.y == y, last.x + last.count == x {
            stretches[stretches.count - 1].count += 1
        } else {
            stretches.append(Stretch(x: x, y: y, count: 1))
        }
    }

    /// Writes the pixels into a picture that begins at `origin` of the region.
    func draw(into pixels: UnsafeMutableRawPointer, stride: Int, origin: (x: Int, y: Int)) {
        var next = 0
        for stretch in stretches {
            let start = pixels + (stretch.y - origin.y) * stride + (stretch.x - origin.x) * 4
            for index in 0..<stretch.count { start.storeBytes(of: colors[next + index], toByteOffset: index * 4, as: UInt32.self) }
            next += stretch.count
        }
    }
}

extension PixelRect {
    fileprivate func isNear(_ row: Int, _ reach: Int) -> Bool { row >= y - reach && row < bottom + reach }

    /// How far away a pixel is, squared, and below zero inside of the box: the further in, the lower.
    fileprivate func distance(_ column: Int, _ row: Int) -> Int {
        let across = max(x - column, column - right + 1), down = max(y - row, row - bottom + 1)
        guard across > 0 || down > 0 else { return max(across, down) - 1 }
        return max(across, 0) * max(across, 0) + max(down, 0) * max(down, 0)
    }
}

extension PixelImage {
    fileprivate func color(x: Int, y: Int) -> UInt32 { data.load(fromByteOffset: y * stride + x * 4, as: UInt32.self) }
}

extension UInt32 {
    /// The same color without any transparency: on white, as it would be read.
    fileprivate var opaque: UInt32 {
        let missing = 255 - (self >> 24)
        guard missing > 0 else { return self }
        let channels = [0, 8, 16].map { (shift: UInt32) -> UInt32 in Swift.min((self >> shift & 0xFF) + missing, 255) << shift }
        return channels.reduce(0xFF00_0000) { $0 | $1 }
    }
}
