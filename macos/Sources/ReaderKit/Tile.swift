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

    /// Where something in the picture is in the region. What reaches beyond the part is cut off.
    func place(_ box: NormalizedRect) -> CGRect {
        let box = box.toImageCoordinates(CGSize(width: width, height: height), origin: .upperLeft)
        func across(_ x: CGFloat) -> CGFloat { min(max(area.minX + (x - inset.x) / zoom, area.minX), area.maxX) }
        func down(_ y: CGFloat) -> CGFloat { min(max(area.minY + (y - inset.y) / zoom, area.minY), area.maxY) }
        let left = across(box.minX), top = down(box.minY)
        return CGRect(x: left, y: top, width: across(box.maxX) - left, height: down(box.maxY) - top)
    }
}

/// Cuts a region into parts, because Vision overlooks small lines in large pictures.
enum Tiling {
    /// Every picture of a large region has this size, or the system would prepare its models for each of them anew. Two
    /// by two of them cover a display of 5120 × 2880 pixels.
    static let width = 2608
    static let height = 1488
    /// What two of them have in common: several lines of text, and most words.
    static let overlap = 96

    /// Around a region that fits into one picture, because text at the very edge is hard to read.
    private static let margin = 32

    /// The parts of a region row by row, each from left to right.
    static func tiles(for region: CGSize, scale: Double) -> [[Tile]] {
        // Text on displays with one pixel per point has only half of the pixels that Vision reads well.
        let zoom = CGFloat(min(max(2 / scale, 1), 2))
        let columns = starts(of: region.width * zoom, size: CGFloat(width))
        let rows = starts(of: region.height * zoom, size: CGFloat(height))
        guard columns.count > 1 || rows.count > 1 else { return [[whole(region, zoom: zoom)]] }
        return rows.map { top in
            columns.map { left -> Tile in
                let part = CGRect(
                    x: left / zoom, y: top / zoom, width: CGFloat(width) / zoom, height: CGFloat(height) / zoom)
                return Tile(
                    area: part.intersection(CGRect(origin: .zero, size: region)), width: width, height: height,
                    inset: .zero, zoom: zoom)
            }
        }
    }

    /// Everything in one picture, however small that makes it.
    static func overview(of region: CGSize) -> Tile {
        whole(region, zoom: min(CGFloat(width) / region.width, CGFloat(height) / region.height))
    }

    private static func whole(_ region: CGSize, zoom: CGFloat) -> Tile {
        let across = min(Int((region.width * zoom).rounded(.up)), width)
        let down = min(Int((region.height * zoom).rounded(.up)), height)
        let left = min(margin, (width - across) / 2), top = min(margin, (height - down) / 2)
        return Tile(
            area: CGRect(origin: .zero, size: region), width: across + 2 * left, height: down + 2 * top,
            inset: CGPoint(x: left, y: top), zoom: zoom)
    }

    /// Where the parts of a length begin: evenly spread, and with at least the overlap in common.
    private static func starts(of length: CGFloat, size: CGFloat) -> [CGFloat] {
        guard length > size else { return [0] }
        let shared = CGFloat(overlap)
        let count = Int(((length - shared) / (size - shared)).rounded(.up))
        return (0..<count).map { (CGFloat($0) * (length - size) / CGFloat(count - 1)).rounded() }
    }
}
