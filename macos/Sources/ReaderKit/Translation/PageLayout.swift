import CoreGraphics
import Foundation
import Lettering
import ScreenshotCore
import ScreenshotKit

/// What the texts on a page look like, and how far their translations may reach. Everything is measured before anything changes.
struct PageLayout: Sendable {
    struct Block: Sendable {
        let style: BlockStyle
        let place: BlockPlace
        /// Blocks that look alike and belong together have the same number.
        let family: Int
    }

    /// By the identifier of the block. The translation of one that is missing here cannot be written into the picture.
    let blocks: [Int: Block]
    /// Pixels per point.
    let scale: CGFloat
    let target: String

    /// About how many characters of a translation fit into the place of a block. 0 if that does not matter.
    func capacity(of id: Int) -> Int {
        blocks[id].map { Typesetter.capacity(of: $0.place, language: target, style: $0.style) } ?? 0
    }

    /// So many lines of a block are looked at. They tell enough about the rest.
    private static let mostLines = 8
    /// So much code is looked at, to know the font of the comments in it.
    private static let mostCode = 100

    /// `wanted` are blocks that are measured although they are kept, because the user has written something for them.
    static func measure(
        _ page: TranslationPage, on picture: Bitmap, region: PixelRect, scale: Double, wanted: Set<Int> = []
    ) async throws -> PageLayout {
        let open = page.blocks.filter { !$0.lines.isEmpty && (!$0.isKept || wanted.contains($0.id)) }
        let code = page.blocks.filter { $0.isKept && $0.language == nil && !$0.lines.isEmpty && $0.text.count >= 8 }.prefix(mostCode)
        async let map = elements(on: picture, region: region, scale: scale)
        let seen = await looks(of: open + code, on: picture, region: region, scale: scale)
        let pixels = CGFloat(scale), ground = Ground(elements: await map, scale: pixels, region: region)
        try Task.checkCancellation()

        let whole = CGRect(x: 0, y: 0, width: region.width, height: region.height).points(pixels)
        let programs = zip(code, seen[open.count...]).filter { $0.1.contains { $0?.isMonospaced == true } }.map { block, _ in
            Program(area: block.area.points(pixels), container: ground.container(of: block.area.points(pixels)), lines: block.lines.count)
        }
        var shapes: [MeasuredBlock] = [], sources: [PageBlock] = [], containers: [CGRect?] = []
        for (block, looks) in zip(open, seen) {
            guard var shape = MeasuredBlock(
                block.text, language: block.language ?? page.source ?? "en", looks: looks, boxes: block.lines.map { $0.points(pixels) },
                isDense: block.isDense, isVertical: block.isVertical, scale: pixels) else { continue }
            let container = ground.container(of: shape.lines.reduce(CGRect.null) { $0.union($1) })
            // A few letters do not show that all are as wide as each other, and Chinese ones never do. The code around them does.
            if Program.surrounds(shape, on: container, programs) { shape.style.isMonospaced = true }
            shapes.append(shape)
            sources.append(block)
            containers.append(container)
        }

        let families = BlockFamilies.unite(&shapes)
        let positions = zip(shapes, containers).map { shape, container in
            BlockAlignment.Position(lines: shape.lines, container: container, size: shape.style.size)
        }
        let measured = Set(sources.map(\.id)), fixed = page.blocks.filter { !measured.contains($0.id) }.map { $0.area.points(pixels) }
        let alignments = BlockAlignment.alignments(of: positions, on: whole, beside: fixed)
        for index in shapes.indices {
            // The columns of a text that runs down begin on the right.
            let alignment = shapes[index].isVertical ? .trailing : turned(
                alignments[index], isParagraph: shapes[index].lines.count > 1, from: sources[index].language ?? page.source, to: page.target)
            shapes[index].style.alignment = alignment
            if alignment != .leading { shapes[index].style.indent = 0 }
        }

        let sites = zip(shapes, containers).map { shape, container -> BlockRoom.Site in
            let limits = (container ?? whole).intersection(whole), ink = shape.lines.reduce(CGRect.null) { $0.union($1) }
            let clearing = picture.read(region) { image in
                FreeSpace(image: image, scale: scale).clearing(
                    around: PixelRect(around: ink.pixels(pixels), in: whole.pixels(pixels)), limits: limits.pixels(pixels))
            }
            return BlockRoom.Site(
                area: shape.area, container: container, clearing: clearing.points(pixels), alignment: shape.style.alignment, middle: shape.middle,
                isVertical: shape.isVertical)
        }
        // Everything else on the page stays where it is, and nothing may be written over it.
        let written = Set(sources.map(\.id))
        let others = page.blocks.filter { !written.contains($0.id) }.map { BlockRoom.Site(area: $0.area.points(pixels), isKept: true) }
        let places = BlockRoom.places(for: sites + others, in: whole)
        var blocks: [Int: Block] = [:]
        for (index, source) in sources.enumerated() {
            blocks[source.id] = Block(style: shapes[index].style, place: places[index], family: families[index])
        }
        return PageLayout(blocks: blocks, scale: pixels, target: page.target)
    }

    // MARK: Looking

    private static func elements(on picture: Bitmap, region: PixelRect, scale: Double) async -> ElementMap? {
        picture.read(region) { try? ElementMap(screen: $0, scale: scale) }
    }

    /// What the core sees in the first lines of each block.
    private static func looks(of blocks: [PageBlock], on picture: Bitmap, region: PixelRect, scale: Double) async -> [[TextLook?]] {
        let bounds = CGRect(x: 0, y: 0, width: region.width, height: region.height)
        return await Shares.map(blocks) { block -> [TextLook?] in
            let isDense = block.isDense
            var looks = block.lines.prefix(mostLines).map { line in
                picture.read(region) { TextEraser.look(of: PixelRect(around: line, in: bounds), in: $0, scale: scale, isDense: isDense) }
            }
            if block.mark != nil, let line = block.lines.first, let look = looks[0] { looks[0] = look.beginning(with: line) }
            return looks
        }
    }

    /// What texts stand on: buttons, cards, cells, fields.
    private struct Ground {
        let elements: ElementMap?
        let scale: CGFloat
        let region: PixelRect

        /// The smallest thing around all of an area, both in points.
        func container(of area: CGRect) -> CGRect? {
            let area = area.pixels(scale), bounds = PixelRect(x: 0, y: 0, width: region.width, height: region.height)
            let boxes = elements?.elements(atX: Int(area.midX), y: Int(area.midY), within: bounds) ?? []
            return boxes.map { CGRect($0) }.first { $0.insetBy(dx: -1, dy: -1).contains(area) }?.points(scale)
        }
    }

    /// Code in letters that are all as wide as each other.
    private struct Program {
        let area: CGRect
        let container: CGRect?
        let lines: Int

        /// Whether a text is a comment in it. A command may also be shown below an ordinary sentence, but on something of its own.
        static func surrounds(_ shape: MeasuredBlock, on container: CGRect?, _ programs: [Program]) -> Bool {
            let near = shape.area.insetBy(dx: -40 * shape.style.size, dy: -4 * shape.style.size)
            let lines = programs.filter { $0.container == container && $0.area.intersects(near) }.reduce(0) { $0 + $1.lines }
            return lines >= (container == nil ? 3 : 1)
        }
    }

    /// Paragraphs begin on the other side when their translation runs the other way. A single line stays at its edge.
    private static func turned(_ alignment: BlockAlignment, isParagraph: Bool, from source: String?, to target: String) -> BlockAlignment {
        func isLeftward(_ language: String) -> Bool { Locale.Language(identifier: language).characterDirection == .rightToLeft }
        guard isParagraph, alignment != .center, let source, isLeftward(source) != isLeftward(target) else { return alignment }
        return isLeftward(target) ? .trailing : .leading
    }
}

extension TextLook {
    /// Without the mark in front of a line, which the core has taken for a letter because it is as close as one. Where a line begins is only
    /// known to about a tenth of its height.
    fileprivate func beginning(with line: CGRect) -> TextLook {
        let start = Int(line.minX), end = ink.x + ink.width
        guard CGFloat(ink.x) < line.minX - line.height / 10, start < end else { return self }
        var look = self
        look.ink = PixelRect(x: start, y: ink.y, width: end - start, height: ink.height)
        return look
    }
}

extension Bitmap {
    /// How high the capital letters in a box of a region are, in pixels. Nil when there is no text to be seen.
    func letterHeight(in box: CGRect, of region: PixelRect, scale: Double) -> CGFloat? {
        let line = PixelRect(around: box, in: CGRect(x: 0, y: 0, width: region.width, height: region.height))
        return read(region) { TextEraser.look(of: line, in: $0, scale: scale, isDense: false) }.map { CGFloat($0.height) }
    }
}
