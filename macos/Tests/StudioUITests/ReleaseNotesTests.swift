import Foundation
import Testing
@testable import StudioUI

@Suite struct ReleaseNotesTests {
    @Test func takesNotesApart() {
        let notes = """
            ## What’s new
            Faster than before.
            On every Mac.

            - First
            - Second,
              continued
              - Nested
            1. One
            2) Two
            """
        #expect(ReleaseNotes.blocks(from: notes) == [
            .heading(level: 2, text: "What’s new"),
            .paragraph("Faster than before.\nOn every Mac."),
            .item(marker: "•", depth: 0, text: "First"),
            .item(marker: "•", depth: 0, text: "Second, continued"),
            .item(marker: "•", depth: 1, text: "Nested"),
            .item(marker: "1.", depth: 0, text: "One"),
            .item(marker: "2.", depth: 0, text: "Two"),
        ])
    }

    @Test func showsOnlyThePartInTheRightLanguage() {
        let notes = "Intro\n## English\n- Fast\n### Fixed\n- Bug\n## 繁體中文\n- 很快\n## 日本語\n- 速い"
        let fast: [ReleaseNotes.Block] = [
            .item(marker: "•", depth: 0, text: "Fast"), .heading(level: 3, text: "Fixed"),
            .item(marker: "•", depth: 0, text: "Bug"),
        ]
        #expect(ReleaseNotes.blocks(from: notes, in: "zh-Hant") == [.item(marker: "•", depth: 0, text: "很快")])
        #expect(ReleaseNotes.blocks(from: notes, in: "ja") == [.item(marker: "•", depth: 0, text: "速い")])
        #expect(ReleaseNotes.blocks(from: notes, in: "en") == fast)
        #expect(ReleaseNotes.blocks(from: notes, in: "zh-Hans") == fast)
        #expect(ReleaseNotes.blocks(from: "## New\n- One", in: "ja").count == 2)
    }

    @Test func headingsNeedASpaceAndLoseTheirTail() {
        #expect(ReleaseNotes.blocks(from: "# C#") == [.heading(level: 1, text: "C#")])
        #expect(ReleaseNotes.blocks(from: "### Fixed ###") == [.heading(level: 3, text: "Fixed")])
        #expect(ReleaseNotes.blocks(from: "#123 is fixed") == [.paragraph("#123 is fixed")])
        #expect(ReleaseNotes.blocks(from: "####### Seven") == [.paragraph("####### Seven")])
    }

    @Test func codeKeepsItsLines() {
        let notes = "```sh\n# not a heading\n  - not a list\n```\nAfter"
        #expect(ReleaseNotes.blocks(from: notes) == [.code("# not a heading\n  - not a list"), .paragraph("After")])
        #expect(ReleaseNotes.blocks(from: "```\nnever closed") == [.code("never closed")])
    }

    @Test func dropsPicturesCommentsAndRules() {
        let notes = """
            <!-- made by
            a machine -->
            Text ![shot](https://example.com/a.png)

            ---

            ![only](https://example.com/b.png)
            """
        #expect(ReleaseNotes.blocks(from: notes) == [.paragraph("Text")])
        #expect(ReleaseNotes.blocks(from: "Text <!-- never closed\n- hidden") == [.paragraph("Text")])
    }

    @Test func readsWindowsLineEndings() {
        #expect(ReleaseNotes.blocks(from: "# A\r\n\r\n- B\r\n") == [
            .heading(level: 1, text: "A"), .item(marker: "•", depth: 0, text: "B"),
        ])
    }

    @Test(arguments: ["", "\n\n", "   "]) func nothingStaysNothing(notes: String) {
        #expect(ReleaseNotes.blocks(from: notes).isEmpty)
    }

    @Test func neverGrowsWithoutLimit() {
        let blocks = ReleaseNotes.blocks(from: String(repeating: "word ", count: 100_000))
        guard case .paragraph(let text) = blocks.first else {
            Issue.record("There is no paragraph")
            return
        }
        #expect(blocks.count == 1 && text.count <= 20_000)
    }

    @Test func deepListsStayReadable() {
        #expect(ReleaseNotes.blocks(from: "                    - deep") == [.item(marker: "•", depth: 3, text: "deep")])
    }

    @Test func rendersEmphasis() {
        let text = ReleaseNotes.inline("**Bold** and `code`")
        #expect(String(text.characters) == "Bold and code")
        #expect(text.runs.contains { $0.inlinePresentationIntent == .stronglyEmphasized })
    }

    @Test func onlySecureLinksCanBeOpened() {
        let links = ["[good](https://example.com)", "[plain](http://example.com)", "[file](file:///etc/passwd)"]
        let text = ReleaseNotes.inline(links.joined(separator: " "))
        #expect(String(text.characters) == "good plain file")
        #expect(text.runs.compactMap { $0.link } == [URL(string: "https://example.com")!])
    }

    @Test(arguments: ["http://a.example", "javascript:alert(1)", "file:///tmp", "x-apple.systempreferences:a"])
    func refusesOtherAddresses(address: String) throws {
        let url = try #require(URL(string: address))
        #expect(!ReleaseNotes.isSafe(url))
    }
}
