import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// What was behind the letters of some blocks. Only the pixels that are different without them are kept, so the copy of the picture on
/// which they were taken off lives no longer than a moment.
struct ErasedPage: Sendable {
    struct Block: Sendable {
        let patch: Patch
        /// Behind the letters is a photo or a pattern: the darkest and the lightest gray of it, from 0 to 255. Nil on even colors.
        let ground: ClosedRange<UInt32>?
    }

    /// By the identifier of the block. One is missing when its letters could not be taken off.
    let blocks: [Int: Block]

    /// Takes off the letters of `open`, and keeps what was behind those of `wanted`, which are some or all of them. The others have
    /// to go at the same time, or what is made up on a photo would contain parts of their letters.
    static func make(
        _ wanted: [PageBlock], among open: [PageBlock], on picture: Bitmap, region: PixelRect, scale: Double
    ) async throws -> ErasedPage {
        let whole = CGRect(x: 0, y: 0, width: region.width, height: region.height), boxes = wanted.flatMap(\.lines)
        let reach = boxes.map { Patch.reach(of: PixelRect(around: $0, in: whole), scale: scale) }.max() ?? 0
        let part = PixelRect(around: CGRect.around(boxes).insetBy(dx: -CGFloat(reach), dy: -CGFloat(reach)), in: whole)
        guard !part.isEmpty else { return ErasedPage(blocks: [:]) }
        let place = PixelRect(x: region.x + part.x, y: region.y + part.y, width: part.width, height: part.height)
        guard let copy = picture.copy(place) else { throw ReaderError.failed }

        let bounds = CGRect(x: 0, y: 0, width: part.width, height: part.height)
        func pixels(of box: CGRect) -> PixelRect { PixelRect(around: box.offsetBy(dx: -CGFloat(part.x), dy: -CGFloat(part.y)), in: bounds) }
        let lines = open.flatMap { block in block.lines.map { Line(block: block.id, box: pixels(of: $0)) } }.filter { !$0.box.isEmpty }
        let marks = wanted.reduce(into: [Int: PixelRect]()) { marks, block in marks[block.id] = block.mark.map { pixels(of: $0) } }
        let kinds = try copy.write { bytes, stride in
            try TextEraser.erase(lines.map(\.box), from: bytes, width: copy.width, height: copy.height, stride: stride, scale: scale)
        }
        try Task.checkCancellation()

        let uneven = Set(zip(lines, kinds).filter { $0.1 == .texture }.map(\.0.block))
        let found = await Shares.map(wanted.map(\.id)) { id -> Block in
            let own = lines.filter { $0.block == id }.map(\.box), reach = own.map { Patch.reach(of: $0, scale: scale) }.max() ?? 0
            let near = CGRect.around(own.map { CGRect($0) }).insetBy(dx: -2 * CGFloat(reach), dy: -2 * CGFloat(reach))
            let neighbors = lines.filter { $0.block != id && CGRect($0.box).intersects(near) }.map {
                Patch.Neighbor(box: $0.box, isEarlier: $0.block < id)
            }
            return picture.read(place) { original in
                copy.read { letters -> Block in
                    var text = own, others = neighbors
                    // The core may have taken it off together with the letters.
                    if let mark = marks[id], !mark.isEmpty, !own.isEmpty {
                        let parts = Patch.divided(own[0], from: mark, in: original, without: letters)
                        text[0] = parts.line
                        others.append(Patch.Neighbor(box: parts.mark, isEarlier: true))
                    }
                    let patch = Patch(of: text, beside: others, in: original, without: letters, origin: (part.x, part.y), scale: scale)
                    return Block(patch: patch, ground: uneven.contains(id) ? letters.grays(in: own) : nil)
                }
            }
        }
        let gone = zip(wanted.map(\.id), found).filter { !$0.1.patch.stretches.isEmpty }
        return ErasedPage(blocks: Dictionary(uniqueKeysWithValues: gone))
    }

    private struct Line: Sendable {
        let block: Int
        let box: PixelRect
    }
}

extension PixelImage {
    /// From the darkest to the lightest gray in some boxes, without the few pixels that are far off.
    fileprivate func grays(in boxes: [PixelRect]) -> ClosedRange<UInt32>? {
        var levels: [UInt32] = []
        for box in boxes {
            for y in Swift.stride(from: box.y, to: box.bottom, by: 3) {
                for x in Swift.stride(from: box.x, to: box.right, by: 3) {
                    let color = data.load(fromByteOffset: y * stride + x * 4, as: UInt32.self)
                    levels.append((54 * (color >> 16 & 0xFF) + 183 * (color >> 8 & 0xFF) + 19 * (color & 0xFF)) >> 8)
                }
            }
        }
        guard !levels.isEmpty else { return nil }
        levels.sort()
        return levels[levels.count / 20]...levels[levels.count - 1 - levels.count / 20]
    }
}
