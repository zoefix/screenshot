import CoreGraphics
import Testing
@testable import Lettering

@Suite struct BlockStyleTests {
    @Test func colorsStayUnlessNobodyCouldReadThem() {
        // The label of a blue button and of a green one, the text of one that is off, and what a field says while it is empty.
        let usual: [(color: UInt32, background: UInt32)] = [
            (0x1C1C1E, 0xFFFFFF), (0xFFFFFF, 0x007AFF), (0xFFFFFF, 0x34C759), (0xBFBFBF, 0xFFFFFF), (0xC5C5C7, 0xFFFFFF),
        ]
        for (color, background) in usual { #expect(BlockStyle.readable(color, on: background) == color) }
        let gray = BlockStyle.readable(0xF2F2F2, on: 0xFFFFFF), pale = BlockStyle.readable(0x262626, on: 0x202020)
        #expect(BlockStyle.contrast(gray, 0xFFFFFF) >= 3 && gray < 0xF2F2F2)
        #expect(BlockStyle.contrast(pale, 0x202020) >= 3 && pale > 0x262626)
        // Nothing is lighter than white, so it goes the other way.
        #expect(BlockStyle.contrast(BlockStyle.readable(0xFFFFFF, on: 0xF0F0F0), 0xF0F0F0) >= 3)
        #expect(abs(BlockStyle.contrast(0, 0xFFFFFF) - 21) < 0.01)
    }
}

@Suite struct BlockAlignmentTests {
    private func alignment(_ line: CGRect, in container: CGRect?, beside others: [BlockAlignment.Position] = []) -> BlockAlignment? {
        BlockAlignment.alignments(of: [BlockAlignment.Position(lines: [line], container: container, size: 13)] + others).first
    }

    private func line(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat) -> CGRect { CGRect(x: x, y: y, width: width, height: 14) }

    @Test func severalLinesTellByThemselves() {
        func lines(_ places: [(CGFloat, CGFloat)]) -> [CGRect] { places.enumerated().map { line($1.0, CGFloat($0) * 20, $1.1) } }
        #expect(BlockAlignment.alignment(of: lines([(10, 300), (10, 280), (10.5, 90)])) == .leading)
        #expect(BlockAlignment.alignment(of: lines([(38, 272), (10, 298), (10, 90)])) == .leading, "with an indentation")
        #expect(BlockAlignment.alignment(of: lines([(10, 300), (60, 200), (110, 100)])) == .center)
        #expect(BlockAlignment.alignment(of: lines([(10, 300), (110, 200), (210, 100)])) == .trailing)
    }

    @Test func aSingleLineGoesByWhatItStandsOn() {
        let button = CGRect(x: 0, y: 0, width: 120, height: 30)
        #expect(alignment(line(30, 8, 60), in: button) == .center)
        #expect(alignment(line(10, 8, 60), in: button) == .leading)
        #expect(alignment(line(52, 8, 60), in: button) == .trailing)
        #expect(alignment(line(300, 8, 60), in: nil) == .leading)
    }

    @Test func aSingleLineGoesByItsNeighbors() {
        let card = CGRect(x: 0, y: 0, width: 300, height: 200)
        func near(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat) -> BlockAlignment.Position {
            BlockAlignment.Position(lines: [line(x, y, width)], container: card, size: 13)
        }
        // It fills the card nearly from one side to the other, but begins where the title begins.
        #expect(alignment(line(20, 40, 256), in: card, beside: [near(20, 16, 90)]) == .leading)
        #expect(alignment(line(100, 40, 100), in: card, beside: [near(60, 16, 180), near(120, 64, 60)]) == .center)
        // The labels of a form end where their fields begin.
        #expect(alignment(line(60, 40, 40), in: card, beside: [near(20, 16, 80), near(45, 64, 55)]) == .trailing)
    }

    /// The title above three cards, and one that only begins where everything begins.
    @Test func aTitleStandsInTheMiddleOfItsPage() {
        let page = CGRect(x: 0, y: 0, width: 1100, height: 560)
        func card(_ x: CGFloat) -> BlockAlignment.Position {
            BlockAlignment.Position(lines: [line(x + 110, 240, 80)], container: CGRect(x: x, y: 140, width: 300, height: 320), size: 13)
        }
        func title(_ area: CGRect, _ others: [BlockAlignment.Position], on page: CGRect?) -> BlockAlignment? {
            BlockAlignment.alignments(of: [BlockAlignment.Position(lines: [area], container: nil, size: 28)] + others, on: page).first
        }
        let cards = [card(80), card(400), card(720)]
        #expect(title(line(430, 60, 240), cards, on: page) == .center)
        // Only a part of the page was selected, but there are still the cards.
        #expect(title(line(430, 60, 240), cards, on: CGRect(x: 60, y: 0, width: 1100, height: 560)) == .center)
        #expect(title(line(80, 60, 240), cards, on: page) == .leading)
        let paragraph = BlockAlignment.Position(lines: [line(300, 120, 200)], container: nil, size: 13)
        #expect(title(line(300, 60, 500), [paragraph], on: page) == .leading, "it begins where the text below it does")
    }

    @Test func theChosenOneOfSeveralBelongsToThem() {
        let bar = CGRect(x: 0, y: 0, width: 300, height: 28), chosen = CGRect(x: 2, y: 2, width: 96, height: 24)
        let segments = [(30.0, chosen), (130, bar), (225, bar)].map { x, container in
            BlockAlignment.Position(lines: [line(x, 7, 40)], container: container, size: 13)
        }
        #expect(BlockAlignment.alignments(of: segments) == [.center, .center, .center])
        // Nobody has read the first one, but the others stand in the middle of a third each.
        let others = [(129.0, 42.0), (222, 56)].map { x, width in BlockAlignment.Position(lines: [line(x, 7, width)], container: bar, size: 13) }
        #expect(BlockAlignment.alignments(of: others) == [.center, .center])
        // A bar that only has something at both of its ends.
        let status = [(20.0, 90.0), (236, 44)].map { x, width in BlockAlignment.Position(lines: [line(x, 7, width)], container: bar, size: 11) }
        #expect(BlockAlignment.alignments(of: status) == [.leading, .trailing])
    }

    /// The head of a table, and what is below it. The dates are no texts to translate, but they show where the column begins.
    @Test func theTitleOfAColumnStandsWhereTheColumnDoes() {
        let head = CGRect(x: 0, y: 0, width: 860, height: 40), row = CGRect(x: 16, y: 41, width: 828, height: 48)
        func title(_ x: CGFloat, _ width: CGFloat) -> BlockAlignment.Position { BlockAlignment.Position(lines: [line(x, 14, width)], container: head, size: 12) }
        let name = BlockAlignment.Position(lines: [line(28, 58, 120)], container: row, size: 13)
        let next = BlockAlignment.Position(lines: [line(28, 108, 90)], container: row.offsetBy(dx: 0, dy: 50), size: 13)
        let badge = BlockAlignment.Position(lines: [line(376, 58, 36)], container: CGRect(x: 342, y: 54, width: 104, height: 23), size: 11)
        let dates = [line(512, 58, 80), line(512, 108, 78)], sizes = [line(780, 58, 52), line(790, 108, 42)]
        let found = BlockAlignment.alignments(of: [title(28, 30), title(342, 40), title(512, 60), title(806, 26), name, next, badge], beside: dates + sizes)
        #expect(found == [.leading, .leading, .leading, .trailing, .leading, .leading, .center])
    }

    @Test func tabsStayWhereTheyAre() {
        let tabs = [40, 120, 210].map { BlockAlignment.Position(lines: [line($0, 10, 50)], container: nil, size: 13) }
        #expect(BlockAlignment.alignments(of: tabs) == [.center, .center, .center])
        #expect(BlockAlignment.alignments(of: Array(tabs.prefix(2))) == [.leading, .leading])
    }
}

@Suite struct BlockFamiliesTests {
    private func block(x: CGFloat, y: CGFloat, size: CGFloat, weight: CGFloat = 400, color: UInt32 = 0) -> MeasuredBlock {
        let area = CGRect(x: x, y: y, width: 80, height: 1.2 * size)
        return MeasuredBlock(
            style: BlockStyle(size: size, weight: weight, color: color), lines: [area], area: area, middle: area.midY, isVertical: false)
    }

    @Test func theEntriesOfAMenuBecomeAlike() {
        let sizes: [CGFloat] = [13, 13.5, 13, 12.5, 13]
        var menu = sizes.enumerated().map { index, size in
            block(x: 20 + CGFloat(index % 2), y: CGFloat(index) * 24, size: size, weight: 380 + CGFloat(index) * 30)
        }
        let families = BlockFamilies.unite(&menu)
        #expect(Set(families).count == 1)
        #expect(menu.map(\.style.size) == [13, 13, 13, 13, 13] && menu.map(\.style.weight) == [400, 400, 400, 400, 400])
        #expect(Set(menu.map(\.area.minX)).count == 1 && menu.map(\.area.maxX) == [100, 101, 100, 101, 100])
    }

    @Test func whatLooksDifferentStaysApart() {
        // A title, the text below it in the same color, and a note in gray.
        var card = [
            block(x: 20, y: 0, size: 17, weight: 600), block(x: 20, y: 30, size: 13), block(x: 20, y: 52, size: 13, color: 0x8E8E93),
            block(x: 20, y: 74, size: 11.5),
        ]
        let families = BlockFamilies.unite(&card)
        #expect(Set(families).count == 4 && card.map(\.style.size) == [17, 13, 13, 11.5])
    }

    @Test func neighborsInARowStandOnOneLine() {
        let tops: [CGFloat] = [10, 10.4, 10.2]
        var row = tops.enumerated().map { index, top in block(x: CGFloat(index) * 100, y: top, size: 13) }
        _ = BlockFamilies.unite(&row)
        #expect(Set(row.map(\.middle)).count == 1)
        #expect(BlockFamilies.mostCommon([12, 13, 13, 14]) == 13 && BlockFamilies.mostCommon([12]) == 12)
    }
}

@Suite struct BlockRoomTests {
    private let bounds = CGRect(x: 0, y: 0, width: 400, height: 300)

    private func places(_ sites: BlockRoom.Site...) -> [BlockPlace] { BlockRoom.places(for: sites, in: bounds) }

    /// Two lines fill a speech bubble as evenly as one fills a button, but the first one stays where it is.
    @Test func severalLinesBeginAtTheTop() {
        let bubble = CGRect(x: 0, y: 0, width: 200, height: 60), text = CGRect(x: 14, y: 10, width: 170, height: 40)
        let bubbled = places(BlockRoom.Site(area: text, container: bubble, middle: 18))[0]
        #expect(!bubbled.isCentered && bubbled.middle == 18 && bubbled.room.minY == text.minY)
        let label = places(BlockRoom.Site(area: text, container: bubble, alignment: .center, middle: 18))[0]
        #expect(label.isCentered && label.middle == 30)
        let button = places(BlockRoom.Site(area: CGRect(x: 60, y: 22, width: 80, height: 16), container: bubble))[0]
        #expect(button.isCentered && button.middle == 30)
    }

    @Test func reachesToTheNextBlock() {
        let found = places(
            .init(area: CGRect(x: 20, y: 20, width: 80, height: 16)), .init(area: CGRect(x: 200, y: 22, width: 60, height: 16)),
            .init(area: CGRect(x: 20, y: 60, width: 100, height: 16)))
        #expect(found[0].room.minX == 20 && found[0].room.maxX == 194 && found[0].room.maxY == 57)
        #expect(found[1].room.maxX > 370 && found[2].room.maxY > 280)
    }

    @Test func staysInsideOfAButton() {
        let button = CGRect(x: 100, y: 100, width: 90, height: 30), text = CGRect(x: 120, y: 108, width: 50, height: 14)
        let place = places(.init(area: text, container: button, alignment: .center))[0]
        #expect(button.contains(place.room) && place.room.midX == text.midX && place.room.width > text.width && place.isCentered)
        // With something else above it, a text begins at the top like everything on a page.
        let title = BlockRoom.Site(area: CGRect(x: 120, y: 101, width: 30, height: 5), container: button)
        #expect(!places(.init(area: text, container: button, alignment: .center), title)[0].isCentered)
    }

    @Test func neighborsShareWhatIsBetweenThem() {
        let first = CGRect(x: 100, y: 10, width: 40, height: 16), second = CGRect(x: 180, y: 10, width: 40, height: 16)
        let tabs = places(.init(area: first, alignment: .center), .init(area: second, alignment: .center))
        #expect(tabs[0].room.maxX < tabs[1].room.minX && tabs[0].room.width > 60)
        let beside = places(.init(area: first, alignment: .center), .init(area: second, alignment: .center, isKept: true))
        #expect(beside[0].room.maxX == 174)
    }

    @Test func aColumnGoesFurtherDownThanTheWholeRoom() {
        let left = CGRect(x: 20, y: 20, width: 100, height: 60), right = CGRect(x: 200, y: 100, width: 100, height: 60)
        let place = places(.init(area: left), .init(area: right))[0]
        #expect(place.room.maxX > 200 && place.room.maxY == 97 && place.depth > 280)
    }

    @Test func iconsAreInTheWay() {
        let clearing = CGRect(x: 0, y: 20, width: 150, height: 30)
        let place = places(.init(area: CGRect(x: 20, y: 20, width: 80, height: 16), clearing: clearing))[0]
        #expect(place.room.maxX == 150 && place.room.maxY == 50)
    }

    @Test func neverLosesTheOriginalPlace() {
        // Boxes that overlap, as reading sometimes finds them.
        let areas = [CGRect(x: 20, y: 20, width: 100, height: 20), CGRect(x: 90, y: 24, width: 100, height: 20)]
        for (place, area) in zip(places(.init(area: areas[0]), .init(area: areas[1])), areas) { #expect(place.room.contains(area)) }
    }
}
