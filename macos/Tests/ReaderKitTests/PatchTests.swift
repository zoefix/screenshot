import CoreGraphics
import Lettering
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct PatchTests {
    /// What is different in two pictures of the same size, seen from a block.
    private func patch(
        _ before: Bitmap, _ after: Bitmap, lines: [PixelRect], beside others: [Patch.Neighbor] = [], origin: (x: Int, y: Int) = (0, 0)
    ) -> Patch {
        before.read { original in
            after.read { letters in Patch(of: lines, beside: others, in: original, without: letters, origin: origin, scale: 1) }
        }
    }

    @Test func hasOnlyThePixelsThatAreDifferent() throws {
        let page = try pixels(width: 60, height: 40) { x, y in (20..<24).contains(x) && (15..<17).contains(y) ? 0xFF00_0000 : 0xFFFF_FFFF }
        let blank = try pixels(width: 60, height: 40) { _, _ in 0xFFFF_FFFF }
        let found = patch(page, blank, lines: [PixelRect(x: 18, y: 12, width: 20, height: 8)], origin: (100, 200))
        #expect(found.stretches == [Patch.Stretch(x: 120, y: 215, count: 4), Patch.Stretch(x: 120, y: 216, count: 4)])
        #expect(found.colors == [UInt32](repeating: 0xFFFF_FFFF, count: 8) && found.area == CGRect(x: 120, y: 215, width: 4, height: 2))
        #expect(patch(blank, blank, lines: [PixelRect(x: 18, y: 12, width: 20, height: 8)]).area.isNull)
    }

    /// Where the boxes of two lines overlap, each letter still belongs to one of them.
    @Test func neighborsShareNothing() throws {
        let page = try pixels(width: 40, height: 40) { _, _ in 0xFF00_0000 }, blank = try pixels(width: 40, height: 40) { _, _ in 0xFFFF_FFFF }
        let upper = PixelRect(x: 5, y: 5, width: 30, height: 14), lower = PixelRect(x: 5, y: 16, width: 30, height: 14)
        let first = patch(page, blank, lines: [upper], beside: [.init(box: lower, isEarlier: false)])
        let second = patch(page, blank, lines: [lower], beside: [.init(box: upper, isEarlier: true)])
        func places(_ patch: Patch) -> Set<Int> {
            Set(patch.stretches.flatMap { stretch in (0..<stretch.count).map { 40 * stretch.y + stretch.x + $0 } })
        }
        #expect(places(first).isDisjoint(with: places(second)) && places(first).count + places(second).count == 1600)
        // Half way through what they have in common one of them ends and the other one begins.
        #expect(places(first).contains(40 * 17 + 20) && places(second).contains(40 * 18 + 20))
    }

    /// The full stop of "1." and the first character behind it, which reading has found two pixels too late.
    @Test func aMarkKeepsItsPixels() throws {
        let page = try pixels(width: 60, height: 40) { x, y in
            let isMark = (12..<15).contains(x) && (20..<23).contains(y), isLetter = (18..<38).contains(x) && (10..<24).contains(y)
            return isMark || isLetter ? 0xFF00_0000 : 0xFFFF_FFFF
        }
        let blank = try pixels(width: 60, height: 40) { _, _ in 0xFFFF_FFFF }
        let line = PixelRect(x: 20, y: 8, width: 20, height: 18), mark = PixelRect(x: 4, y: 8, width: 16, height: 18)
        let parts = page.read { original in blank.read { letters in Patch.divided(line, from: mark, in: original, without: letters) } }
        #expect(parts.line == PixelRect(x: 17, y: 8, width: 23, height: 18) && parts.mark == PixelRect(x: 4, y: 8, width: 13, height: 18))
        let found = patch(page, blank, lines: [parts.line], beside: [.init(box: parts.mark, isEarlier: true)])
        #expect(found.area == CGRect(x: 18, y: 10, width: 20, height: 14))
    }

    @Test func whatIsTransparentBecomesOpaque() throws {
        let page = try pixels(width: 4, height: 4) { _, _ in 0xFF00_0000 }, blank = try pixels(width: 4, height: 4) { _, _ in 0x8010_2030 }
        let found = patch(page, blank, lines: [PixelRect(x: 0, y: 0, width: 4, height: 4)])
        #expect(Set(found.colors) == [0xFF8F_9FAF])
    }
}

@Suite struct AtlasTests {
    @Test func boxesTakeUpLittleRoom() {
        let boxes = [(width: 100, height: 20), (width: 40, height: 60), (width: 0, height: 0), (width: 300, height: 30), (width: 80, height: 60)]
        let shelves = Shelves(boxes, gap: 2)
        let places = zip(shelves.places, boxes).map { CGRect(x: $0.x, y: $0.y, width: $1.width, height: $1.height) }
        for (index, place) in places.enumerated() where !place.isEmpty {
            #expect(place.maxX <= CGFloat(shelves.width) && place.maxY <= CGFloat(shelves.height))
            for other in places[(index + 1)...] where !other.isEmpty { #expect(!place.insetBy(dx: -1, dy: -1).intersects(other)) }
        }
        #expect(shelves.width == 300 && shelves.height < 160)
        #expect(Shelves([], gap: 2).width == 0 && Shelves([(width: 0, height: 0)], gap: 2).height == 0)
    }

    @Test func thereIsNothingButThePatchAndTheLetters() throws {
        let page = try pixels(width: 200, height: 60) { x, y in x < 30 && y < 30 ? 0xFF00_0000 : 0xFFFF_FFFF }
        let blank = try pixels(width: 200, height: 60) { _, _ in 0xFFFF_FFFF }
        let patch = page.read { original in
            blank.read { letters in
                Patch(of: [PixelRect(x: 0, y: 0, width: 30, height: 30)], beside: [], in: original, without: letters, origin: (0, 0), scale: 2)
            }
        }
        let area = CGRect(x: 20, y: 0, width: 60, height: 30), style = BlockStyle(size: 40, color: 0x0A6EE6)
        let typeset = Typesetter.set(
            "一", language: "zh-Hant", style: style, place: BlockPlace(area: area, room: area, depth: 30, middle: 15), scale: 2)
        let picture = Atlas.Picture(typeset: typeset, patch: patch, glow: nil), bounds = CGRect(x: 0, y: 0, width: 200, height: 60)
        let place = picture.area(scale: 2, in: bounds)
        #expect(place.minX == 0 && place.minY == 0 && place.maxX > 60 && place == place.integral && bounds.contains(place))
        let (atlas, places) = try #require(Atlas.draw([picture], areas: [place], scale: 2, colorSpace: page.colorSpace))
        #expect(places == [CGRect(origin: .zero, size: place.size)] && atlas.width == Int(place.width))
        let colors = atlas.read { image in
            (0..<image.height).map { y in (0..<image.width).map { image.data.load(fromByteOffset: y * image.stride + $0 * 4, as: UInt32.self) } }
        }
        // White where the letters were, transparent beside the new ones, and these in the color they were given.
        #expect(colors[2][2] == 0xFFFF_FFFF && colors[29][29] == 0xFFFF_FFFF && colors[2][34] == 0)
        #expect(colors.joined().contains(0xFF0A_6EE6))
    }
}

@Suite struct FreeSpaceTests {
    private let text = PixelRect(x: 40, y: 20, width: 40, height: 16)

    private func clearing(_ picture: Bitmap) -> CGRect {
        picture.read { FreeSpace(image: $0, scale: 2).clearing(around: text, limits: CGRect(origin: .zero, size: picture.size)) }
    }

    @Test func anIconIsInTheWay() throws {
        let page = try pixels(width: 300, height: 100) { x, y in (180..<200).contains(x) && (24..<34).contains(y) ? 0xFF33_3333 : 0xFFF6_F6F7 }
        #expect(clearing(page) == CGRect(x: 0, y: 20, width: 172, height: 80))
        let line = try pixels(width: 300, height: 100) { _, y in y == 60 ? 0xFFD0_D0D0 : 0xFFFF_FFFF }
        #expect(clearing(line) == CGRect(x: 0, y: 20, width: 300, height: 32))
    }

    @Test func aGradientIsNothingAtAll() throws {
        let page = try pixels(width: 300, height: 100) { x, y in 0xFF00_0000 | UInt32(x * 255 / 300) << 16 | UInt32(y * 2) }
        #expect(clearing(page) == CGRect(x: 0, y: 20, width: 300, height: 80))
    }

    @Test func nobodyCanTellOnAPhoto() throws {
        let page = try pixels(width: 300, height: 100) { x, y in 0xFF00_0000 | UInt32((x * 7919 + y * 104_729) % 256) << 8 }
        #expect(clearing(page) == CGRect(x: 0, y: 0, width: 300, height: 100))
    }
}
