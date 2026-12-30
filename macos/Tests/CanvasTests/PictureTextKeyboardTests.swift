import AppKit
import ScreenshotKit
import Testing
@testable import Canvas

/// Text in a picture for those who have no mouse, or do not see it.
@Suite struct PictureTextKeyboardTests {
    private static let link = "https://aurora.example"

    /// Two paragraphs, one with an address in it, and a code. Every letter is 10 pixels wide.
    private func view() -> PictureTextView {
        func line(_ text: String, y: CGFloat) -> TextLine {
            var words: [TextWord] = [], start = 0
            for word in text.split(separator: " ") {
                let area = CGRect(x: 10 * CGFloat(start), y: y, width: 10 * CGFloat(word.count), height: 20)
                words.append(TextWord(range: start..<start + word.count, area: area))
                start += word.count + 1
            }
            return TextLine(text: text, area: CGRect(x: 0, y: y, width: 10 * CGFloat(text.count), height: 20), confidence: 1, words: words)
        }
        let lines = [line("See \(Self.link) now", y: 0), line("The end", y: 60)]
        let result = ReadResult(
            blocks: lines.map { TextBlock(lines: [$0], text: $0.text, area: $0.area) }, text: lines.map(\.text).joined(separator: "\n"),
            codes: [FoundCode(text: "WIFI:T:WPA;", isQR: true, area: CGRect(x: 300, y: 60, width: 60, height: 60))])
        let view = PictureTextView(pixels: CGSize(width: 400, height: 200))
        view.frame = CGRect(x: 0, y: 0, width: 200, height: 100)
        view.show(PictureText(result))
        return view
    }

    @Test func tabGoesThroughEverythingThatCanBeTaken() throws {
        let view = view(), tab = try keyPress(48, "\t"), back = try keyPress(48, "\t", .shift)
        for text in ["See \(Self.link) now", Self.link, "The end", "WIFI:T:WPA;"] {
            #expect(view.handleKey(tab) && view.selectedText == text)
        }
        #expect(!view.handleKey(tab) && view.selectedText == "WIFI:T:WPA;", "whoever is around it goes on from here")
        #expect(view.handleKey(back) && view.selectedText == "The end")
        view.clearSelection()
        #expect(view.selectedText == nil)
        #expect(view.handleKey(back) && view.selectedText == "WIFI:T:WPA;")
    }

    @Test func shiftAndTheArrowsTakeInMoreOrLess() throws {
        let view = view()
        let left = try keyPress(123, "", .shift), right = try keyPress(124, "", .shift), word = try keyPress(123, "", [.shift, .option])
        #expect(!view.handleKey(left), "without a selection the arrows are for whoever is around it")
        for _ in 0..<3 { _ = view.handleKey(try keyPress(48, "\t")) }
        #expect(view.selectedText == "The end")
        #expect(view.handleKey(left) && view.selectedText == "The en")
        #expect(view.handleKey(right) && view.selectedText == "The end")
        #expect(view.handleKey(word) && view.selectedText == "The ")
        #expect(try !view.handleKey(keyPress(123)), "without Shift as well")
    }

    @Test func whatIsCopiedIsWhatIsSelected() throws {
        let view = view()
        var copied: [String] = []
        view.onCopy = { copied.append($0) }
        _ = view.handleKey(try keyPress(48, "\t", .shift))
        view.copy(nil)
        view.selectAll(nil)
        view.copy(nil)
        #expect(copied == ["WIFI:T:WPA;", "See \(Self.link) now\nThe end"])
    }

    @Test func voiceOverHearsAllOfItAndGetsToTheLinks() throws {
        let view = view()
        var copied: [String] = []
        view.onCopy = { copied.append($0) }
        #expect(view.isAccessibilityElement() && view.accessibilityValue() as? String == "See \(Self.link) now\nThe end\nWIFI:T:WPA;")
        let actions = try #require(view.accessibilityCustomActions())
        #expect(actions.map(\.name) == ["read.open \(Self.link)", "action.copy \(Self.link)", "action.copy WIFI:T:WPA;"])
        #expect(actions[1].handler?() == true && copied == [Self.link])
        view.show(nil)
        #expect(!view.isAccessibilityElement())
    }

    @Test func everyStopIsSaid() throws {
        let view = view(), ear = Ear(), tab = try keyPress(48, "\t")
        ear.listen { for _ in 0..<5 { _ = view.handleKey(tab) } }
        #expect(ear.words == ["See \(Self.link) now", Self.link, "The end", "WIFI:T:WPA;"])
    }
}
