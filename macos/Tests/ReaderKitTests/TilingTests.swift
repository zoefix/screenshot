import CoreGraphics
import Testing
import Vision
@testable import ReaderKit

@Suite struct TilingTests {
    @Test func twoByTwoTilesCoverALargeDisplay() {
        let tiles = Tiling.tiles(for: CGSize(width: 5120, height: 2880), scale: 2)
        #expect(tiles.map { $0.map(\.area.minX) } == [[0, 2512], [0, 2512]])
        #expect(tiles.map { $0.map(\.area.minY) } == [[0, 0], [1392, 1392]])
        for tile in tiles.joined() {
            #expect(tile.area.size == CGSize(width: 2608, height: 1488))
            #expect(tile.width == 2608 && tile.height == 1488 && tile.zoom == 1 && tile.inset == .zero)
        }
    }

    @Test(arguments: [1, 1.5, 2, 3]) func tilesLeaveNoGapsAndShareEnough(scale: Double) {
        let sizes: [(CGFloat, CGFloat)] = [(2609, 100), (2700, 1500), (3024, 1964), (900, 20_000), (5121, 2881)]
        for (width, height) in sizes {
            let tiles = Tiling.tiles(for: CGSize(width: width, height: height), scale: scale)
            let zoom = CGFloat(min(max(2 / scale, 1), 2))
            #expect(tiles.joined().allSatisfy { $0.zoom == zoom && $0.width == 2608 && $0.height == 1488 })
            check(tiles[0].map(\.area), of: width, zoom: zoom, start: \.minX, end: \.maxX)
            check(tiles.map { $0[0].area }, of: height, zoom: zoom, start: \.minY, end: \.maxY)
        }
    }

    /// The parts of a length have to cover all of it and to overlap by 96 pixels of the picture, give or take one.
    private func check(
        _ parts: [CGRect], of length: CGFloat, zoom: CGFloat, start: KeyPath<CGRect, CGFloat>,
        end: KeyPath<CGRect, CGFloat>
    ) {
        #expect(parts[0][keyPath: start] == 0)
        #expect(abs(parts[parts.count - 1][keyPath: end] - length) < 1)
        for (part, next) in zip(parts, parts.dropFirst()) {
            #expect((part[keyPath: end] - next[keyPath: start]) * zoom >= 95)
        }
    }

    @Test func aSmallRegionGetsRoomAroundIt() {
        let tiles = Tiling.tiles(for: CGSize(width: 400, height: 200), scale: 2)
        #expect(tiles == [[Tile(
            area: CGRect(x: 0, y: 0, width: 400, height: 200), width: 464, height: 264, inset: CGPoint(x: 32, y: 32),
            zoom: 1)]])
        let full = Tiling.tiles(for: CGSize(width: 2608, height: 1400), scale: 2)[0][0]
        #expect(full.width == 2608 && full.height == 1464 && full.inset == CGPoint(x: 0, y: 32))
    }

    @Test func smallTextIsMadeLarger() {
        let tile = Tiling.tiles(for: CGSize(width: 400, height: 200), scale: 1)[0][0]
        #expect(tile.zoom == 2 && tile.width == 864 && tile.height == 464)
        #expect(Tiling.tiles(for: CGSize(width: 1920, height: 1080), scale: 1).joined().count == 4)
    }

    @Test func anOverviewFitsIntoOneTile() {
        let tile = Tiling.overview(of: CGSize(width: 5120, height: 2880))
        #expect(tile.area == CGRect(x: 0, y: 0, width: 5120, height: 2880))
        #expect(tile.width <= Tiling.width && tile.height <= Tiling.height && tile.width > 2400)
    }

    @Test func leadsFromAPictureBackToTheRegion() {
        let tile = Tiling.tiles(for: CGSize(width: 400, height: 200), scale: 1)[0][0]
        // Vision counts from the bottom.
        let box = NormalizedRect(x: 132 / 864, y: 1 - 92 / 464, width: 50 / 864, height: 20 / 464)
        let place = tile.place(box), expected = CGRect(x: 50, y: 20, width: 25, height: 10)
        #expect(abs(place.minX - expected.minX) < 0.01 && abs(place.minY - expected.minY) < 0.01)
        #expect(abs(place.maxX - expected.maxX) < 0.01 && abs(place.maxY - expected.maxY) < 0.01)
        #expect(tile.place(.fullImage) == tile.area)
    }
}
