import CoreGraphics
import Foundation
import Lettering
import ScreenshotCore
import ScreenshotKit

/// The pictures of several blocks in one piece of shared memory. Wherever the original shows through they are transparent.
enum Atlas {
    /// What a block looks like with its translation.
    struct Picture {
        let typeset: Typeset
        let patch: Patch
        /// Behind the letters, so that they can be read on a photo. Nil where nothing is needed.
        let glow: CGColor?

        /// Everything that is drawn, in whole pixels of the region. Empty when that is nothing.
        func area(scale: CGFloat, in bounds: CGRect) -> CGRect {
            // Letters have soft edges, and the glow is wider than they are.
            let margin: CGFloat = glow == nil ? 2 : 2 + 2 * Atlas.blur * scale
            let letters = typeset.ink.isNull ? typeset.ink : typeset.ink.pixels(scale).insetBy(dx: -margin, dy: -margin)
            let whole = letters.union(patch.area).intersection(bounds)
            return whole.isNull || whole.isEmpty ? .zero : whole.integral.intersection(bounds)
        }
    }

    /// No display and no layer takes more in one direction.
    static let longestSide = 16_384
    /// Between two pictures, so that nothing of the neighbor is seen when they are shown smaller.
    private static let gap = 2
    /// How soft the glow is, in points.
    private static let blur: CGFloat = 2.5

    /// Draws the pictures next to each other. `areas` are where they belong, and the places that come back where they are now. Nil when
    /// there is no memory, or when they are too large for one atlas.
    static func draw(_ pictures: [Picture], areas: [CGRect], scale: CGFloat, colorSpace: CGColorSpace) -> (atlas: Bitmap, places: [CGRect])? {
        let shelves = Shelves(areas.map { (width: Int($0.width), height: Int($0.height)) }, gap: gap)
        guard shelves.width <= longestSide, shelves.height <= longestSide,
              let atlas = Bitmap(width: max(shelves.width, 1), height: max(shelves.height, 1), colorSpace: colorSpace),
              let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        let places = zip(shelves.places, areas).map { CGRect(x: CGFloat($0.x), y: CGFloat($0.y), width: $1.width, height: $1.height) }
        let isDrawn = atlas.write { bytes, stride -> Bool in
            memset(bytes, 0, stride * atlas.height)
            // The colors were taken from the picture as numbers, and get into it as the same numbers.
            guard let context = CGContext(
                data: bytes, width: atlas.width, height: atlas.height, bitsPerComponent: 8, bytesPerRow: stride, space: sRGB,
                bitmapInfo: Bitmap.info.rawValue) else { return false }
            for ((picture, area), place) in zip(zip(pictures, areas), places) where !area.isEmpty {
                let corner = bytes + Int(place.minY) * stride + Int(place.minX) * 4
                picture.patch.draw(into: corner, stride: stride, origin: (Int(area.minX), Int(area.minY)))
            }
            context.setAllowsFontSmoothing(true)
            context.setShouldSmoothFonts(true)
            context.setAllowsFontSubpixelPositioning(true)
            context.setShouldSubpixelPositionFonts(true)
            context.translateBy(x: 0, y: CGFloat(atlas.height))
            context.scaleBy(x: 1, y: -1)
            for ((picture, area), place) in zip(zip(pictures, areas), places) where !area.isEmpty {
                context.saveGState()
                context.clip(to: place)
                context.translateBy(x: place.minX - area.minX, y: place.minY - area.minY)
                context.scaleBy(x: scale, y: scale)
                if let glow = picture.glow { context.setShadow(offset: .zero, blur: blur * scale, color: glow) }
                picture.typeset.draw(in: context)
                context.restoreGState()
            }
            context.flush()
            return true
        }
        return isDrawn ? (atlas, places) : nil
    }
}

/// Puts boxes next to each other in rows, the highest ones first, so that they take up little room together.
struct Shelves {
    private(set) var places: [(x: Int, y: Int)]
    private(set) var width = 0
    private(set) var height = 0

    init(_ boxes: [(width: Int, height: Int)], gap: Int) {
        places = Array(repeating: (x: 0, y: 0), count: boxes.count)
        let content = boxes.reduce(0) { $0 + ($1.width + gap) * ($1.height + gap) }
        // About as wide as it gets high.
        let limit = max(Int(Double(content).squareRoot() * 1.1), boxes.map(\.width).max() ?? 0)
        var x = 0, y = 0, row = 0
        for index in boxes.indices.sorted(by: { (boxes[$0].height, $1) > (boxes[$1].height, $0) }) where boxes[index].width > 0 {
            let box = boxes[index]
            if x > 0, x + box.width > limit { (x, y, row) = (0, y + row + gap, 0) }
            places[index] = (x: x, y: y)
            row = max(row, box.height)
            (width, height) = (max(width, x + box.width), max(height, y + row))
            x += box.width + gap
        }
    }
}
