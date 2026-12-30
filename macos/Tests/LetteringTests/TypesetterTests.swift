import CoreGraphics
import Foundation
import Testing
@testable import Lettering

@Suite struct TypesetterTests {
    private let style = BlockStyle(size: 14)
    private let sentence = "Point Aurora at any folder. It rebuilds only what you have touched, and nothing else."

    @Test func aShortTextKeepsItsSizeAndItsPlace() {
        let area = CGRect(x: 40, y: 40, width: 120, height: 17)
        let typeset = Typesetter.set("建立專案", "zh-Hant", style, BlockPlace(area))
        #expect(typeset.size == 14 && !typeset.isTruncated && typeset.frame.minX == 40 && abs(typeset.ink.midY - area.midY) < 1)
    }

    @Test func aButtonStaysInTheMiddle() {
        let area = CGRect(x: 40, y: 40, width: 50, height: 17), centered = BlockStyle(size: 14, alignment: .center)
        let typeset = Typesetter.set("取消", "zh-Hant", centered, BlockPlace(area, room: area.insetBy(dx: -20, dy: 0)))
        #expect(abs(typeset.ink.midX - area.midX) < 0.5)
        // A sign with half of its room empty does not push the letters aside.
        let open = Typesetter.set("「開啟」", "zh-Hant", centered, BlockPlace(area, room: area.insetBy(dx: -40, dy: 0)))
        #expect(abs(open.ink.midX - area.midX) < 0.5)
    }

    @Test func twoLinesStayInTheMiddleOfAButton() {
        let area = CGRect(x: 20, y: 20, width: 60, height: 17), room = CGRect(x: 8, y: 3, width: 84, height: 51)
        let centered = BlockStyle(size: 14, alignment: .center)
        let typeset = Typesetter.set("Restore the window", "en", centered, BlockPlace(area, room: room, isCentered: true))
        #expect(typeset.lines.count == 2 && !typeset.isTruncated && abs(typeset.ink.midY - area.midY) < 3 && room.contains(typeset.ink))
        // Both lines have about the same length.
        let widths = typeset.lines.map { LineBreaker.width(of: $0.line) }
        #expect(widths[0] < 1.8 * widths[1] && widths[1] < 1.8 * widths[0])
    }

    @Test func aLongTextGetsMoreLinesThenSmallerThenCutOff() {
        let area = CGRect(x: 0, y: 0, width: 200, height: 17)
        let tall = Typesetter.set(sentence, "en", style, BlockPlace(area, room: CGRect(x: 0, y: 0, width: 200, height: 80)))
        #expect(tall.size == 14 && !tall.isTruncated && tall.frame.height > 40 && tall.frame.maxX <= 200.5)
        let low = Typesetter.set(sentence, "en", style, BlockPlace(area, room: CGRect(x: 0, y: 0, width: 230, height: 46)))
        #expect(low.size < 14 && low.size >= 11.2 && !low.isTruncated)
        let tiny = Typesetter.set(sentence, "en", style, BlockPlace(area))
        #expect(tiny.isTruncated && tiny.size >= 11 && tiny.ink.maxX <= 201)
    }

    @Test func narrowLettersComeBeforeThreeDots() {
        // Room for about three quarters of the word.
        let area = CGRect(x: 0, y: 0, width: 58, height: 17)
        let typeset = Typesetter.set("Notifications", "en", style, BlockPlace(area))
        #expect(!typeset.isTruncated && typeset.lines.count == 1 && typeset.frame.maxX <= 58.5)
    }

    @Test func wordsStayWhole() {
        let area = CGRect(x: 0, y: 0, width: 60, height: 80)
        let typeset = Typesetter.set("Benutzereinstellungen ändern", "de", style, BlockPlace(area, middle: 9))
        #expect(typeset.isTruncated)
        let room = CGRect(x: 0, y: 0, width: 160, height: 80)
        let wide = Typesetter.set("Benutzereinstellungen ändern", "de", style, BlockPlace(area, room: room, middle: 9))
        #expect(!wide.isTruncated && wide.lines.count == 2)
    }

    @Test func aParagraphKeepsItsWidth() {
        let paragraph = BlockStyle(size: 14, lineHeight: 20), area = CGRect(x: 0, y: 0, width: 220, height: 57)
        let place = BlockPlace(area, room: CGRect(x: 0, y: 0, width: 600, height: 57), middle: 8.5)
        let typeset = Typesetter.set("把 Aurora 指向任何資料夾。只有你改過的部分會重新建置。", "zh-Hant", paragraph, place)
        #expect(typeset.frame.width <= 224 && typeset.size == 14 && typeset.lines.count == 2)
        // The first line is where it was, and Chinese gets a little more air between the lines.
        let bases = typeset.lines.map(\.origin.y)
        #expect(abs(typeset.lines[0].origin.y - 8.5 - 5.4) < 1 && bases[1] - bases[0] >= 20)
    }

    @Test func aParagraphKeepsItsIndentation() {
        let paragraph = BlockStyle(size: 14, lineHeight: 20, indent: 28)
        let typeset = Typesetter.set(sentence, "en", paragraph, BlockPlace(CGRect(x: 10, y: 0, width: 300, height: 80), middle: 8.5))
        #expect(typeset.lines[0].origin.x == 38 && typeset.lines[1].origin.x == 10)
    }

    @Test func aFamilyHasOneSize() {
        let area = CGRect(x: 0, y: 0, width: 200, height: 17)
        let typeset = Typesetter.set("Save", language: "en", style: style, place: BlockPlace(area), scale: 2, largest: 13)
        #expect(typeset.size == 13)
    }

    @Test func arabicBeginsOnTheRight() {
        let area = CGRect(x: 0, y: 0, width: 200, height: 17), trailing = BlockStyle(size: 14, alignment: .trailing)
        let typeset = Typesetter.set("Aurora جاهز الآن.", "ar", trailing, BlockPlace(area))
        #expect(abs(typeset.ink.maxX - 200) < 1 && !typeset.isTruncated)
    }

    @Test func thereIsAirBetweenTheScripts() {
        #expect(LetteredText.seams(in: "把Aurora指向 folder，3個") == [0, 6, 17])
        #expect(LetteredText.seams(in: "Hello, world 1").isEmpty && LetteredText.seams(in: "").isEmpty)
        func width(_ language: String) -> CGFloat {
            Typesetter.set("파일3개", language, style, BlockPlace(CGRect(x: 0, y: 0, width: 200, height: 17))).frame.width
        }
        #expect(width("ko") < width("zh-Hant"), "Korean has spaces of its own")
    }

    @Test func knowsHowMuchFits() {
        let place = BlockPlace(CGRect(x: 0, y: 0, width: 280, height: 40), middle: 8.5)
        #expect((30...40).contains(Typesetter.capacity(of: place, language: "zh-Hant", style: style)))
        #expect(Typesetter.capacity(of: place, language: "en", style: style) > 60)
        #expect(Typesetter.capacity(of: BlockPlace(.zero), language: "en", style: style) == 1)
    }

    @Test(arguments: ["", "\n\n", "👩‍👩‍👧‍👦👩‍👩‍👧‍👦", String(repeating: "長", count: 5000), String(repeating: "a\u{301}", count: 3000)], [false, true])
    func survivesAnything(text: String, isVertical: Bool) throws {
        var place = BlockPlace(CGRect(x: 10, y: 10, width: 30, height: 10))
        place.isVertical = isVertical
        let typeset = Typesetter.set(text, "zh-Hant", style, place)
        try Sheet(width: 60, height: 40).draw(typeset)
        #expect(typeset.size > 0)
    }
}

/// Text that runs down.
@Suite struct ColumnSetterTests {
    private func place(_ area: CGRect, room: CGRect? = nil) -> BlockPlace {
        var place = BlockPlace(area, room: room, middle: area.maxX - 10)
        place.isVertical = true
        return place
    }

    /// Each stretch of rows or columns with something dark in it.
    private func stretches(_ all: Range<Int>, _ isDark: (Int) throws -> Bool) rethrows -> [Range<Int>] {
        var found: [Range<Int>] = []
        for index in all where try isDark(index) {
            if let last = found.last, last.upperBound == index {
                found[found.count - 1] = last.lowerBound..<index + 1
            } else {
                found.append(index..<index + 1)
            }
        }
        return found
    }

    @Test func charactersStandUprightBelowEachOther() throws {
        let sheet = try Sheet(width: 80, height: 100)
        let typeset = Typesetter.set("一一一", "ja", BlockStyle(size: 20, isDense: true), place(CGRect(x: 40, y: 10, width: 20, height: 62)))
        sheet.draw(typeset)
        // Three strokes from left to right, one below the other. On their side they would be a single long one.
        let rows = try stretches(sheet.rows) { try sheet.isDark(row: $0) }
        let columns = try stretches(sheet.columns) { try sheet.isDark(column: $0) }
        #expect(rows.count == 3 && rows.allSatisfy { $0.count < 12 })
        let stroke = try #require(columns.first)
        #expect(columns.count == 1 && stroke.count > 24 && abs(stroke.lowerBound + stroke.upperBound - 200) <= 4)
        #expect(typeset.isVertical && !typeset.isTruncated)
        for row in rows { #expect(typeset.ink.minY * 2 <= CGFloat(row.lowerBound) && typeset.ink.maxY * 2 >= CGFloat(row.upperBound)) }
    }

    @Test func columnsFollowFromRightToLeft() {
        let area = CGRect(x: 20, y: 10, width: 80, height: 120)
        let typeset = Typesetter.set("縦書きの日本語は右から左へ読みます", "ja", BlockStyle(size: 16, isDense: true, lineHeight: 26), place(area))
        #expect(typeset.lines.count == 3 && typeset.size == 16 && !typeset.isTruncated)
        let origins = typeset.lines.map(\.origin)
        for (origin, next) in zip(origins, origins.dropFirst()) { #expect(abs(origin.x - next.x - 26) < 0.01 && next.y == origin.y) }
    }

    @Test func latinWordsStayUprightWhereThereIsRoom() {
        let style = BlockStyle(size: 16, isDense: true, lineHeight: 26)
        let wide = Typesetter.set("Read from right to left", "en", style, place(CGRect(x: 0, y: 0, width: 200, height: 120)))
        #expect(!wide.isVertical && !wide.isTruncated)
        let narrow = Typesetter.set("Exit", "en", BlockStyle(size: 16, isDense: true), place(CGRect(x: 0, y: 0, width: 16, height: 90)))
        #expect(narrow.isVertical && !narrow.isTruncated)
    }
}
