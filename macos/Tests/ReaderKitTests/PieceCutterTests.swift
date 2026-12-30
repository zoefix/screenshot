import CoreGraphics
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ReaderKit

/// Letters are half as wide as a line is high here, and all others as wide as that.
@Suite struct PieceCutterTests {
    /// The pieces of a block whose text the core has put together from these lines.
    private func pieces(_ kind: BlockKind, _ text: String, _ lines: MadeLine...) -> [Piece] {
        let seen = lines.compactMap { $0.seen(in: CGRect(x: 0, y: 0, width: 4000, height: 4000)) }
        let block = ArrangedBlock(kind: kind, cell: nil, lines: seen.indices.map { UInt32($0) }, text: text)
        return PieceCutter(seen: seen).pieces(of: block)
    }

    @Test(arguments: [
        ("• First item", 2), ("•First", 1), ("- First", 2), ("1. First", 3), ("12) First", 4), ("(3) First", 4), ("a) First", 3), ("1.安裝", 2),
        ("// Say hello", 3), ("/// Says hello", 4), ("/* Hello */", 3), ("# Heading", 2), ("## Heading", 3), ("-- Comment", 3), ("<!-- Note", 5),
        ("12 // Say hello", 6), ("12 files // folders", 0), ("5 -- 3", 0),
        ("First", 0), ("-5 degrees", 0), ("1.5 GB", 0), ("2026. The end", 0), ("e.g. this", 0), ("#topic", 0), ("•", 0), ("1. ", 0), ("", 0),
        ("(and) so", 0),
    ]) func knowsWhatStandsInFrontOfAText(text: String, length: Int) {
        #expect(LineMark.length(in: text) == length)
    }

    @Test func aBulletStaysWhereItIs() throws {
        let item = try #require(pieces(.listItem, "• Copies the image", MadeLine("• Copies the image", x: 100, y: 100)).first)
        #expect(item.kind == .item && item.text == "Copies the image" && !item.isKept)
        // The bullet has 30 pixels, and the space behind it 15.
        #expect(item.lines == [CGRect(x: 145, y: 100, width: 240, height: 30)] && item.area == item.lines[0])
        // The next line of the item begins wherever it does.
        let long = try #require(pieces(
            .listItem, "1. Copies the image to the clipboard", MadeLine("1. Copies the image", x: 100, y: 100),
            MadeLine("to the clipboard", x: 145, y: 140)).first)
        #expect(long.text == "Copies the image to the clipboard" && long.lines.map(\.minX) == [145, 145])
    }

    @Test func codeStaysAndItsCommentsDoNot() {
        let code = pieces(
            .paragraph, "func hi() {\n    // Say hello\n    print(\"Hi\") // now\n}", MadeLine("func hi() {", x: 100, y: 100),
            MadeLine("// Say hello", x: 160, y: 140), MadeLine("print(\"Hi\") // now", x: 160, y: 180), MadeLine("}", x: 100, y: 220))
        #expect(code.map(\.isKept) == [true, false, false, true])
        #expect(code[1].text == "Say hello" && code[1].lines.map(\.minX) == [205])
        // The comment begins after 15 letters, and the line ends after 18.
        #expect(code[2].text == "now" && code[2].lines.map(\.minX) == [385] && code[2].area.maxX == 430)
    }

    @Test func linesOfCodeStayTogether() throws {
        let code = pieces(
            .paragraph, "let a = b.c\nreturn a;", MadeLine("let a = b.c", x: 100, y: 100), MadeLine("return a;", x: 100, y: 140))
        #expect(code == [Piece(
            kind: .paragraph, text: "let a = b.c\nreturn a;", area: CGRect(x: 100, y: 100, width: 165, height: 70),
            lines: [CGRect(x: 100, y: 100, width: 165, height: 30), CGRect(x: 100, y: 140, width: 135, height: 30)], isKept: true)])
    }

    @Test func linesOfAnAddressAreTextsOfTheirOwn() {
        let address = pieces(
            .paragraph, "Aurora Example\nOpen every day", MadeLine("Aurora Example", x: 100, y: 100), MadeLine("Open every day", x: 100, y: 140))
        #expect(address.map(\.text) == ["Aurora Example", "Open every day"] && address.allSatisfy { $0.lines.count == 1 })
    }

    @Test func aMagnifyingGlassIsNoLetter() {
        func field(_ gap: CGFloat) -> SeenLine {
            let icon = SeenWord(range: 0..<1, area: CGRect(x: 100, y: 100, width: 24, height: 30))
            let word = SeenWord(range: 2..<8, area: CGRect(x: 124 + gap, y: 100, width: 90, height: 30))
            return SeenLine(text: "Q Search", area: icon.area.union(word.area), confidence: 1) { [icon, word] }
        }
        func text(_ line: SeenLine) -> [String] {
            let block = ArrangedBlock(kind: .button, cell: nil, lines: [0], text: line.text)
            return PieceCutter(seen: [line]).pieces(of: block).map(\.text)
        }
        #expect(text(field(16)) == ["Search"] && text(field(7)) == ["Q Search"])
    }

    @Test func turnedTextHasNoPlace() {
        func piece(_ text: String, _ area: CGRect, slant: Double) -> Piece? {
            let line = SeenLine(text: text, area: area, confidence: 1, slant: slant) { [] }
            let block = ArrangedBlock(kind: .paragraph, cell: nil, lines: [0], text: text)
            return PieceCutter(seen: [line]).pieces(of: block).first
        }
        let wide = CGRect(x: 0, y: 0, width: 300, height: 40), tall = CGRect(x: 0, y: 0, width: 40, height: 300)
        #expect(piece("Slanted a little", wide, slant: 8)?.lines == [wide] && piece("Slanted", wide, slant: 24)?.lines == [])
        // Only characters stand below each other. Latin letters are lying on their side.
        #expect(piece("縦書きの日本語", tall, slant: 1)?.lines == [tall] && piece("On its side", tall, slant: 0)?.lines == [])
        #expect(piece("Slanted", wide, slant: 24)?.area == wide)
    }
}

@Suite struct PageMakerTests {
    private func maker(_ target: String = "zh-Hant", second: String = "en", glossary: Glossary = Glossary()) -> PageMaker {
        PageMaker(target: target, second: second, source: nil, glossary: glossary)
    }

    private func page(_ texts: String..., target: String = "zh-Hant") -> TranslationPage {
        let blocks = texts.enumerated().map { index, text in
            PageBlock(
                id: index + 1, kind: .paragraph, text: text, area: CGRect(x: 0, y: index * 40, width: 200, height: 30), lines: [], language: nil,
                isKept: false)
        }
        return TranslationPage(blocks: blocks, target: target)
    }

    @Test func keepsWhatHasNothingToTranslate() {
        let page = maker().page(from: page("Are you sure you want to delete this file?", "https://example.com", "1,234", "Export", "開啟檔案"))
        #expect(page.blocks.map(\.isKept) == [false, true, true, false, true])
        #expect(page.blocks.map(\.language) == ["en", nil, nil, "en", "zh-Hant"])
        #expect(page.source == "en" && page.target == "zh-Hant")
    }

    @Test func aPageInTheWantedLanguageGoesIntoTheSecond() {
        let texts = page("螢幕截圖會留在這台電腦上，不會傳送到任何地方", "也不需要註冊帳號，選好範圍之後按一下就好", "OK")
        let english = maker().page(from: texts)
        #expect(english.target == "en" && english.source == "zh-Hant" && english.blocks.map(\.isKept) == [false, false, true])
        // Whoever has chosen the language of the page means the rest of it.
        let same = maker(second: "zh-Hant").page(from: texts)
        #expect(same.target == "zh-Hant" && same.blocks.map(\.isKept) == [true, true, false])
    }

    @Test func aPageCanBeTranslatedAgain() {
        let first = maker().page(from: page("Aurora", "Are you sure you want to delete this file?"))
        let kept = maker(glossary: Glossary([.init(word: "Aurora")])).page(from: first)
        #expect(kept.blocks.map(\.isKept) == [true, false] && kept.blocks[0].language == nil)
        let changed = maker(glossary: Glossary([.init(word: "Aurora", translation: "極光")])).page(from: kept)
        #expect(changed.blocks.map(\.isKept) == [false, false])
        let japanese = maker("ja").page(from: first)
        #expect(japanese.target == "ja" && japanese.blocks.map(\.isKept) == [false, false])
    }

    @Test func onlyWhatIsConfidentialIsReported() {
        let secrets = FoundSecret.Kind.allCases.map { FoundSecret(kind: $0, areas: [.zero]) }
        let page = maker().page(of: Findings(lines: [], arrangement: Arrangement(blocks: [], text: "", layout: ""), secrets: secrets))
        #expect(page.blocks.isEmpty && page.source == nil && Set(page.secrets.map(\.kind)) == [.card, .key])
        let contacts = PageMaker.contacts(on: self.page("Write to anna@example.com", "Nothing here"))
        #expect(contacts == [CGRect(x: 0, y: 0, width: 200, height: 30)])
    }
}
