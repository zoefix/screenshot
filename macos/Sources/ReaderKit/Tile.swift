import CoreGraphics
import Vision

/// A part of the region, and the picture of it that Vision gets to see.
struct Tile: Equatable, Sendable {
    /// In pixels of the region.
    let area: CGRect
    /// Of the picture, in pixels of its own.
    let width: Int
    let height: Int
    /// Where the part begins in the picture. What is around it belongs to nothing.
    let inset: CGPoint
    /// Pixels of the picture for each one of the region.
    let zoom: CGFloat

    /// Where something is in the picture, in pixels from the top left.
    func pixels(of box: NormalizedRect) -> CGRect {
        box.toImageCoordinates(CGSize(width: width, height: height), origin: .upperLeft)
    }

    /// Where a part of the region is in the picture.
    func pixels(of part: CGRect) -> CGRect {
        CGRect(
            x: inset.x + (part.minX - area.minX) * zoom, y: inset.y + (part.minY - area.minY) * zoom, width: part.width * zoom, height: part.height * zoom)
    }

    /// A part of the picture as one of its own, given in whole pixels of it. What it has of the margin still belongs to nothing.
    func part(_ box: CGRect) -> Tile {
        Tile(
            area: place(box), width: Int(box.width), height: Int(box.height),
            inset: CGPoint(x: max(inset.x - box.minX, 0), y: max(inset.y - box.minY, 0)), zoom: zoom)
    }

    func place(_ box: NormalizedRect) -> CGRect { place(pixels(of: box)) }

    /// Where something in the picture is in the region. What reaches beyond the part is cut off.
    func place(_ box: CGRect) -> CGRect {
        func across(_ x: CGFloat) -> CGFloat { min(max(area.minX + (x - inset.x) / zoom, area.minX), area.maxX) }
        func down(_ y: CGFloat) -> CGFloat { min(max(area.minY + (y - inset.y) / zoom, area.minY), area.maxY) }
        let left = across(box.minX), top = down(box.minY)
        return CGRect(x: left, y: top, width: across(box.maxX) - left, height: down(box.maxY) - top)
    }
}

/// Cuts a region into parts, because Vision overlooks small lines in large pictures. In one of 2600 × 1500 pixels that
/// happens to every other line of 9 points, and more often than not to all of them at once.
enum Tiling {
    /// Up to here it finds text of 7 points and more.
    static let widest = 1248
    static let highest = 1600
    /// What two of them have in common: several lines of text, and most words. More of it is better where that takes no
    /// further picture, up to where it would only be work.
    static let overlap = 96...256

    /// Around a region that fits into one picture, because text at the very edge is hard to read.
    private static let margin = 32

    /// The parts of a region row by row, each from left to right.
    static func tiles(for region: CGSize, scale: Double) -> [[Tile]] {
        // Text on displays with one pixel per point has only half of the pixels that Vision reads well.
        let zoom = CGFloat(min(max(2 / scale, 1), 2))
        let columns = Side(region.width * zoom, longest: widest), rows = Side(region.height * zoom, longest: highest)
        guard columns.starts.count > 1 || rows.starts.count > 1 else { return [[whole(region, zoom: zoom)]] }
        return rows.starts.map { top in
            columns.starts.map { left -> Tile in
                let part = CGRect(
                    x: left / zoom, y: top / zoom, width: CGFloat(columns.length) / zoom, height: CGFloat(rows.length) / zoom)
                return Tile(
                    area: part.intersection(CGRect(origin: .zero, size: region)), width: columns.length, height: rows.length,
                    inset: .zero, zoom: zoom)
            }
        }
    }

    /// Everything in one picture, however small that makes it.
    static func overview(of region: CGSize) -> Tile {
        whole(region, zoom: min(CGFloat(widest) / region.width, CGFloat(highest) / region.height))
    }

    private static func whole(_ region: CGSize, zoom: CGFloat) -> Tile {
        let across = min(Int((region.width * zoom).rounded(.up)), widest)
        let down = min(Int((region.height * zoom).rounded(.up)), highest)
        let left = min(margin, (widest - across) / 2), top = min(margin, (highest - down) / 2)
        return Tile(
            area: CGRect(origin: .zero, size: region), width: across + 2 * left, height: down + 2 * top,
            inset: CGPoint(x: left, y: top), zoom: zoom)
    }

    /// The width or the height of a region, in parts of the same length.
    private struct Side {
        let starts: [CGFloat]
        let length: Int

        init(_ whole: CGFloat, longest: Int) {
            guard whole > CGFloat(longest) else {
                starts = [0]
                length = Int(whole.rounded(.up))
                return
            }
            let least = CGFloat(overlap.lowerBound), most = CGFloat(overlap.upperBound)
            let count = ((whole - least) / (CGFloat(longest) - least)).rounded(.up)
            let part = min(((whole + (count - 1) * most) / count).rounded(.up), CGFloat(longest))
            length = Int(part)
            starts = (0..<Int(count)).map { (CGFloat($0) * (whole - part) / (count - 1)).rounded() }
        }
    }
}
