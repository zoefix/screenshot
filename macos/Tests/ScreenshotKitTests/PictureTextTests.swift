import CoreGraphics
import ScreenshotKit
import Testing

@Suite struct PictureTextTests {
    private enum Way { case right, left, down }

    /// A line whose letters are all 10 pixels wide and 20 high.
    private func line(_ text: String, x: CGFloat, y: CGFloat, _ way: Way = .right) -> TextLine {
        func place(_ start: Int, _ count: Int) -> CGRect {
            let offset = CGFloat(start) * 10, length = CGFloat(count) * 10
            return switch way {
            case .right: CGRect(x: x + offset, y: y, width: length, height: 20)
            case .left: CGRect(x: x - offset - length, y: y, width: length, height: 20)
            case .down: CGRect(x: x, y: y + offset, width: 20, height: length)
            }
        }
        var words: [TextWord] = [], start = 0
        for word in text.split(separator: " ", omittingEmptySubsequences: false) {
            if !word.isEmpty {
                words.append(TextWord(range: start..<start + word.utf16.count, area: place(start, word.utf16.count)))
            }
            start += word.utf16.count + 1
        }
        return TextLine(text: text, area: place(0, text.utf16.count), confidence: 1, words: words)
    }

    private func text(_ text: String, _ blocks: [[TextLine]], codes: [FoundCode] = []) -> PictureText {
        PictureText(ReadResult(blocks: blocks.map { TextBlock(lines: $0, text: "", area: .zero) }, text: text, codes: codes))
    }

    @Test func aSelectionReadsLikeTheWholeText() {
        let page = text("An example of mended text\nNext", [
            [line("An exam-", x: 0, y: 0), line("ple of mended", x: 0, y: 30), line("text", x: 0, y: 60)], [line("Next", x: 0, y: 120)],
        ])
        let start = page.place(closestTo: CGPoint(x: 29, y: 10)), end = page.place(closestTo: CGPoint(x: 64, y: 40))
        #expect(start == 3 && end == 13)
        #expect(page[3..<13] == "example of")
        #expect(page.areas(of: 3..<13) == [CGRect(x: 30, y: 0, width: 50, height: 20), CGRect(x: 0, y: 30, width: 60, height: 20)])
        #expect(page.paragraph(at: 10) == 0..<25 && page.paragraph(at: 27) == 26..<30)
        #expect(page[page.range] == "An example of mended text\nNext")
    }

    @Test func thePlaceIsBetweenTheClosestLetters() {
        let page = text("mmmm mm", [[line("mmmm mm", x: 100, y: 50)]])
        for (x, place) in [(60, 0), (104, 0), (108, 1), (121, 2), (139, 4), (144, 4), (147, 5), (166, 7), (400, 7)] {
            #expect(page.place(closestTo: CGPoint(x: x, y: 60)) == place, "\(x)")
        }
        // Far above the text begins, and far below it ends.
        #expect(page.place(closestTo: CGPoint(x: 130, y: 0)) == 0 && page.place(closestTo: CGPoint(x: 110, y: 200)) == 7)
        #expect(page.place(closestTo: CGPoint(x: 121, y: 80)) == 2)
        #expect(page.hasText(at: CGPoint(x: 97, y: 52)) && !page.hasText(at: CGPoint(x: 90, y: 52)))
    }

    @Test func aWordOfUnevenLettersIsMeasured() throws {
        let page = text("illW", [[line("illW", x: 0, y: 0)]])
        // Three narrow letters take up less than half of the word.
        #expect(page.place(closestTo: CGPoint(x: 15, y: 10)) == 3)
        let last = try #require(page.areas(of: 3..<4).first)
        #expect(last.width > 18 && last.maxX == 40)
    }

    @Test func charactersOfChineseStandAlone() {
        let words = (0..<4).map { TextWord(range: $0..<$0 + 1, area: CGRect(x: $0 * 20, y: 0, width: 20, height: 20)) }
        let page = text("螢幕截圖", [[TextLine(text: "螢幕截圖", area: CGRect(x: 0, y: 0, width: 80, height: 20), confidence: 1, words: words)]])
        #expect(page.place(closestTo: CGPoint(x: 42, y: 10)) == 2 && page[2..<4] == "截圖")
        #expect(page.areas(of: 2..<4) == [CGRect(x: 40, y: 0, width: 40, height: 20)])
    }

    @Test func followsTheDirectionOfTheText() {
        let hebrew = text("שלום עולם", [[line("שלום עולם", x: 200, y: 0, .left)]])
        #expect(hebrew.place(closestTo: CGPoint(x: 199, y: 10)) == 0 && hebrew.place(closestTo: CGPoint(x: 100, y: 10)) == 9)
        #expect(hebrew.areas(of: 0..<4) == [CGRect(x: 160, y: 0, width: 40, height: 20)])

        let upright = text("縦書き 文章", [[line("縦書き 文章", x: 50, y: 0, .down)]])
        #expect(upright.place(closestTo: CGPoint(x: 60, y: 1)) == 0 && upright.place(closestTo: CGPoint(x: 60, y: 70)) == 6)
        #expect(upright.areas(of: 4..<6) == [CGRect(x: 50, y: 40, width: 20, height: 20)])
    }

    @Test func cellsOfATableAreApart() {
        let page = text("Name\tSize\n\t2 MB", [[line("Name", x: 0, y: 0)], [line("Size", x: 100, y: 0)], [line("2 MB", x: 100, y: 30)]])
        #expect(page.paragraph(at: 6) == 5..<9)
        #expect(page.place(closestTo: CGPoint(x: 101, y: 40)) == 11 && page[11..<15] == "2 MB")
    }

    @Test func knowsItsCodes() {
        let code = FoundCode(text: "https://example.com", isQR: true, area: CGRect(x: 10, y: 10, width: 50, height: 50))
        let page = text("", [], codes: [code])
        #expect(page.isEmpty && page.code(at: CGPoint(x: 20, y: 20)) == code && page.code(at: .zero) == nil)
        #expect(page.place(closestTo: .zero) == nil && page.areas(of: 0..<5).isEmpty && page[0..<9] == "")
    }

    @Test func wordsThatFitNowhereAreLeftOut() {
        var odd = line("one two", x: 0, y: 0)
        odd.words.append(TextWord(range: 5..<90, area: .zero))
        odd.words.append(TextWord(range: 3..<4, area: .zero))
        let page = text("one two", [[odd], [line("three", x: 0, y: 30)]])
        #expect(page.lineAreas.count == 1 && page.place(closestTo: CGPoint(x: 500, y: 10)) == 7)
    }
}
