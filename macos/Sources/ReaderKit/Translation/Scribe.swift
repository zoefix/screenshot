import CoreGraphics
import Lettering
import ScreenshotCore
import ScreenshotKit

/// Sets translations the way the originals looked, and draws them.
struct Scribe: Sendable {
    /// A translation in its place. Without lines it can only be read apart from the picture.
    struct Draft: Sendable {
        let wording: Wording
        var typeset: Typeset?

        var id: Int { wording.id }
    }

    /// A family becomes smaller together, down to this part of its size. Whoever needs less than that does so alone.
    private static let leastShare: CGFloat = 0.9

    private let layout: PageLayout
    private let erased: ErasedPage
    /// The whole region in pixels.
    private let bounds: CGRect
    private let colorSpace: CGColorSpace
    /// The size that each family has got so far, compared with that of the originals.
    private var sizes: [Int: CGFloat] = [:]

    init(layout: PageLayout, erased: ErasedPage, region: PixelRect, colorSpace: CGColorSpace) {
        self.layout = layout
        self.erased = erased
        self.colorSpace = colorSpace
        bounds = CGRect(x: 0, y: 0, width: region.width, height: region.height)
    }

    mutating func drafts(of wordings: [Wording]) -> [Draft] {
        var drafts = wordings.map { Draft(wording: $0, typeset: set($0)) }
        var needs: [Int: [CGFloat]] = [:]
        for draft in drafts {
            guard let typeset = draft.typeset, let block = layout.blocks[draft.id] else { continue }
            needs[block.family, default: []].append(typeset.size / block.style.size)
        }
        for (family, shares) in needs {
            // A single one that is far too long does not make all others smaller, but several of them do.
            let near = shares.filter { $0 >= Self.leastShare }, areMany = 4 * (shares.count - near.count) >= shares.count
            sizes[family] = min(sizes[family] ?? 1, areMany && near.count < shares.count ? Self.leastShare : near.min() ?? 1)
        }
        for index in drafts.indices {
            guard let typeset = drafts[index].typeset, let block = layout.blocks[drafts[index].id], let share = sizes[block.family],
                  typeset.size > share * block.style.size + 0.01 else { continue }
            drafts[index].typeset = set(drafts[index].wording, largest: share * block.style.size)
        }
        return drafts
    }

    private func set(_ wording: Wording, largest: CGFloat = .infinity) -> Typeset? {
        guard let block = layout.blocks[wording.id], erased.blocks[wording.id] != nil else { return nil }
        return Typesetter.set(
            wording.text, language: layout.target, style: block.style, place: block.place, scale: layout.scale, largest: largest)
    }

    // MARK: Drawing

    /// All of them in one atlas, or in several when they are too large for that.
    func pictures(of drafts: [Draft]) -> [(atlas: Bitmap, blocks: [LetteredBlock])] {
        guard !drafts.isEmpty else { return [] }
        let pictures = drafts.map { picture(of: $0) }, areas = pictures.map { $0?.area(scale: layout.scale, in: bounds) ?? .zero }
        let drawn = zip(pictures, areas).compactMap { picture, area in picture.map { ($0, area) } }
        if let (atlas, places) = Atlas.draw(drawn.map(\.0), areas: drawn.map(\.1), scale: layout.scale, colorSpace: colorSpace) {
            var next = places.makeIterator()
            let blocks = zip(drafts, zip(pictures, areas)).map { draft, target -> LetteredBlock in
                let place = target.0 == nil ? CGRect.zero : next.next() ?? .zero
                return LetteredBlock(
                    id: draft.id, text: draft.wording.text, area: target.1, place: place, isTruncated: draft.typeset?.isTruncated ?? false,
                    origin: draft.wording.origin)
            }
            return [(atlas, blocks)]
        }
        guard drafts.count > 1 else {
            // It is too large by itself, but the text can still be read.
            let isWritten = pictures[0] != nil
            return isWritten ? self.pictures(of: drafts.map { Draft(wording: $0.wording, typeset: nil) }) : []
        }
        let middle = drafts.count / 2
        return self.pictures(of: Array(drafts[..<middle])) + self.pictures(of: Array(drafts[middle...]))
    }

    private func picture(of draft: Draft) -> Atlas.Picture? {
        guard let typeset = draft.typeset, let ground = erased.blocks[draft.id], let block = layout.blocks[draft.id] else { return nil }
        return Atlas.Picture(typeset: typeset, patch: ground.patch, glow: ground.ground.flatMap { Self.glow(behind: block.style.color, on: $0) })
    }

    /// Letters on a photo need something that sets them apart wherever it is about as light as they are.
    private static func glow(behind color: UInt32, on ground: ClosedRange<UInt32>) -> CGColor? {
        let extremes = [ground.lowerBound, ground.upperBound].map { $0 << 16 | $0 << 8 | $0 }
        guard extremes.contains(where: { BlockStyle.contrast(color, $0) < 3 }) else { return nil }
        let isLight = BlockStyle.contrast(color, 0x000000) > BlockStyle.contrast(color, 0xFFFFFF)
        return CGColor(srgbRed: isLight ? 0 : 1, green: isLight ? 0 : 1, blue: isLight ? 0 : 1, alpha: 0.7)
    }
}
