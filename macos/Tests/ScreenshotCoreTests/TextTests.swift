import ScreenshotCore
import Testing

@Suite struct TextTests {
    @Test func mendsAParagraphBelowItsHeading() {
        let found = arrangeLines(lines: [
            PlacedLine(text: "puter and never leaves it.", x: 40, y: 124, width: 185, height: 18),
            PlacedLine(text: "About pictures", x: 40, y: 40, width: 190, height: 30),
            PlacedLine(text: "Every picture stays on this com-", x: 40, y: 100, width: 240, height: 18),
        ])
        #expect(found.blocks.map(\.kind) == [.heading, .paragraph])
        #expect(found.blocks.map(\.lines) == [[1], [2, 0]])
        #expect(found.text == "About pictures\nEvery picture stays on this computer and never leaves it.")
        #expect(found.layout == "About pictures\n\nEvery picture stays on this com-\nputer and never leaves it.")
    }

    @Test func countsPlacesInUTF16() throws {
        let text = "😀 anna@example.com"
        let secret = try #require(findSecrets(text: text).first)
        #expect(secret.kind == .email)
        let start = String.Index(utf16Offset: Int(secret.start), in: text)
        let end = String.Index(utf16Offset: Int(secret.end), in: text)
        #expect(text[start..<end] == "anna@example.com")
    }

    @Test func leavesOrdinaryTextAlone() {
        #expect(findSecrets(text: "螢幕截圖 2026-12-29 14:20，2560 × 1440").isEmpty)
        #expect(arrangeLines(lines: []).blocks.isEmpty)
    }
}
