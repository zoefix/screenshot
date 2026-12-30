import CoreGraphics
import Testing
@testable import ReaderKit

/// What several tiles have seen of made-up lines, put together again.
@Suite struct PageTests {
    /// The edges of the tiles are at 2512 and 2608 from the left, and at 1392 and 1488 from the top.
    private func read(_ lines: [MadeLine], width: CGFloat = 5120, height: CGFloat = 2880) -> [SeenLine] {
        let tiles = Tiling.tiles(for: CGSize(width: width, height: height), scale: 2)
        return Page.joined(tiles.map { row in
            row.map { tile in Page(area: tile.area, lines: lines.compactMap { $0.seen(in: tile.area) }) }
        })
    }

    @Test(arguments: [
        MadeLine("The recognized text goes on from one tile to the next without a gap", x: 2000, y: 500),
        MadeLine("螢幕截圖會留在這台電腦上，不會傳送到任何地方", x: 2200, y: 500, height: 40),
        MadeLine("把圖片存到 Finder 裡的資料夾，或是貼到其他地方", x: 2300, y: 500, height: 34),
        // Neither of the tiles sees all of this word.
        MadeLine("recognitionLanguagesAndEverythingElse", x: 2400, y: 500, height: 40),
        MadeLine("שלום עולם זה טקסט ארוך מאוד", x: 2700, y: 500, way: .left),
        MadeLine("縦書きの日本語の文章はタイルの端で切れてしまう", x: 800, y: 1100, way: .down),
    ]) func aLineAcrossTheEdgeBecomesWhole(line: MadeLine) throws {
        let found = read([line])
        #expect(found.map(\.text) == [line.text])
        let whole = try #require(found.first)
        #expect(whole.area == line.area)
        // Every word is still where it was.
        let words = whole.words(), units = Array(whole.text.utf16)
        let letters = words.map { String(decoding: units[$0.range], as: UTF16.self) }.joined()
        #expect(letters == line.text.filter { $0 != " " })
        for word in words { #expect(word.area == line.place(of: word.range)) }
    }

    @Test(arguments: ["Open Finder", "開啟檔案", "x", "圖", "recognitionLanguages"], [22, 30, 60] as [CGFloat])
    func nothingIsLostOrDoubledWhereverItIs(text: String, height: CGFloat) {
        for x in stride(from: 2300.0, to: 2640, by: 1) {
            let found = read([MadeLine(text, x: x, y: 500, height: height)]).map(\.text)
            #expect(found == [text], "\(x)")
        }
        for y in stride(from: 1340.0, to: 1520, by: 1) {
            let found = read([MadeLine(text, x: 2500, y: y, height: height)]).map(\.text)
            #expect(found == [text], "\(y)")
        }
    }

    @Test func neighborsInTwoColumnsStayApart() {
        let lines = [MadeLine("Name", x: 2470, y: 700), MadeLine("Size", x: 2590, y: 700)]
        #expect(Set(read(lines).map(\.text)) == ["Name", "Size"])
    }

    @Test func aFullPageComesOutAsItIs() {
        let lines = (0..<74).map { number -> MadeLine in
            let x = CGFloat(30 + number * 37), y = CGFloat(10 + number * 38)
            return MadeLine("Line \(number) of the page 第\(number)行", x: x, y: y)
        }
        let found = read(lines)
        #expect(found.count == lines.count)
        for line in lines { #expect(found.contains { $0.text == line.text && $0.area == line.area }) }
    }

    @Test func aLineMayGoOverThreeTiles() {
        let text = String(repeating: "This line goes on and on over three tiles ", count: 8) + "end"
        let line = MadeLine(text, x: 300, y: 40)
        #expect(read([line], width: 7000, height: 100).map(\.text) == [line.text])
    }

    /// The left tile shows only a part of the code, and something in it was read as text.
    @Test func aCodeInTheNextTileCountsAsWell() {
        let left = CGRect(x: 0, y: 0, width: 1229, height: 1568), right = CGRect(x: 973, y: 0, width: 1229, height: 1568)
        let text = MadeLine("Scan this code", x: 1000, y: 200), code = CGRect(x: 1150, y: 300, width: 108, height: 108)
        let nonsense = SeenLine(text: "口際", area: CGRect(x: 1155, y: 320, width: 60, height: 30), confidence: 0.3) { [] }
        let pages = [
            Page(area: left, lines: [text.seen(in: left), nonsense].compactMap(\.self)),
            Page(area: right, lines: [text.seen(in: right)].compactMap(\.self), codes: [code]),
        ]
        #expect(Page.joined([pages]).map(\.text) == ["Scan this code"])
    }

    @Test func thereMayBeNothing() {
        #expect(read([]).isEmpty)
        #expect(Page.joined([]).isEmpty)
    }
}
