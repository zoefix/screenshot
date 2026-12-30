import CoreGraphics
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct CodeFinderTests {
    private func code(
        _ text: String, x: CGFloat, y: CGFloat = 0, width: CGFloat = 100, height: CGFloat = 100
    ) -> FoundCode {
        FoundCode(text: text, isQR: true, area: CGRect(x: x, y: y, width: width, height: height))
    }

    @Test func aCodeInTwoTilesIsOne() {
        let codes = [code("one", x: 0), code("one", x: 2), code("two", x: 300)]
        #expect(CodeFinder.distinct(codes).map(\.text).sorted() == ["one", "two"])
    }

    @Test func theSameTextMayBeInTwoPlaces() {
        #expect(CodeFinder.distinct([code("one", x: 0), code("one", x: 400)]).count == 2)
    }

    @Test func aCodeThatWasCutGivesWay() {
        let codes = [code("12", x: 0, width: 60), code("1234", x: 0)]
        #expect(CodeFinder.distinct(codes) == [code("1234", x: 0)])
    }

    @Test func whatIsReadInACodeIsNoText() {
        func line(_ text: String, _ area: CGRect) -> SeenLine { SeenLine(text: text, area: area, confidence: 0.3) { [] } }
        let lines = [
            line("Scan this code", CGRect(x: 60, y: 40, width: 190, height: 28)), line("口際", CGRect(x: 60, y: 140, width: 75, height: 35)),
            line("ロF", CGRect(x: 40, y: 100, width: 60, height: 28)), line("Valid today", CGRect(x: 150, y: 120, width: 200, height: 28)),
        ]
        let texts = CodeFinder.texts(lines, outside: [CGRect(x: 60, y: 100, width: 108, height: 108)])
        #expect(texts.map(\.text) == ["Scan this code", "Valid today"] && CodeFinder.texts(lines, outside: []).count == 4)
    }

    @Test func aBarCodeIsOnlyALine() {
        let codes = [code("978", x: 0, y: 40, height: 1), code("978", x: 1, y: 60, height: 0)]
        #expect(CodeFinder.distinct(codes).count == 1)
    }
}
