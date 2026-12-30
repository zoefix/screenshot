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

    @Test func aBarCodeIsOnlyALine() {
        let codes = [code("978", x: 0, y: 40, height: 1), code("978", x: 1, y: 60, height: 0)]
        #expect(CodeFinder.distinct(codes).count == 1)
    }
}
