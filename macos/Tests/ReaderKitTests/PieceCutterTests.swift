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
        return PieceCutter(seen: seen, blocks: [block]).pieces(of: block)
    }

    @Test(arguments: [
        ("• First item", 2), ("•First", 1), ("- First", 2), ("1. First", 3), ("12) First", 4), ("(3) First", 4), ("a) First", 3), ("1.安裝", 2),
        ("// Say hello", 3), ("/// Says hello", 4), ("/* Hello */", 3), ("# Heading", 2), ("## Heading", 3), ("-- Comment", 3), ("<!-- Note", 5),
        ("✓ Toolbar", 2), ("♥顯示工具列", 1), ("🎉🎉 Party", 3), ("・上着", 1), ("√ Done", 2), ("© 2026 Aurora", 0), ("㈱山田", 0), ("℃", 0),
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

    /// One that is as close as a letter could be taken for a part of the text, and would go with it.
    @Test func thePlaceOfAMarkIsRemembered() throws {
        let number = try #require(pieces(.listItem, "1.安裝", MadeLine("1.安裝", x: 100, y: 100)).first)
        #expect(number.text == "安裝" && number.lines == [CGRect(x: 130, y: 100, width: 60, height: 30)])
        #expect(number.mark == CGRect(x: 100, y: 100, width: 30, height: 30))
        // This is where macOS 27 finds a bullet and a word without any space between them. It reads one nevertheless.
        let bullet = latin([("•", 40, 8), ("First", 50, 50), ("item", 107, 44)])
        #expect(bullet?.text == "First item" && bullet?.mark == CGRect(x: 40, y: 62, width: 10, height: 54))
        // In one box with the word it could be anywhere.
        let joined = latin([("•Willow", 37, 88), ("trees", 127, 60)])
        #expect(joined?.text == "Willow trees" && joined?.mark == nil)
        #expect(pieces(.paragraph, "No mark", MadeLine("No mark", x: 100, y: 100)).first?.mark == nil)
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
        func field(_ gap: CGFloat, _ name: String = "Search") -> SeenLine {
            let icon = SeenWord(range: 0..<1, area: CGRect(x: 100, y: 100, width: 24, height: 30))
            let word = SeenWord(range: 2..<2 + name.count, area: CGRect(x: 124 + gap, y: 100, width: 90, height: 30))
            return SeenLine(text: "Q " + name, area: icon.area.union(word.area), confidence: 1) { [icon, word] }
        }
        func text(_ line: SeenLine) -> [String] {
            let block = ArrangedBlock(kind: .button, cell: nil, lines: [0], text: line.text)
            return PieceCutter(seen: [line], blocks: [block]).pieces(of: block).map(\.text)
        }
        #expect(text(field(16, "Rating")) == ["Rating"] && text(field(7, "Rating")) == ["Q Rating"])
        // Nobody has to measure what stands in front of this word.
        #expect(text(field(7)) == ["Search"])
    }

    /// "v Show Toolbar" with a tick in front of it, the way macOS 27 has seen it: the box of the tick reaches up to the next word.
    @Test func aTickIsNoLetter() {
        func text(_ sign: String, step: CGFloat, _ rest: [(String, CGFloat)]) -> String? {
            var words = [SeenWord(range: 0..<1, area: CGRect(x: 78, y: 0, width: step - 3, height: 22))], text = sign, x = 78 + step
            for (word, width) in rest {
                let isDense = word.count == 1, start = text.utf16.count + (isDense ? 0 : 1)
                text += (isDense ? "" : " ") + word
                words.append(SeenWord(range: start..<start + word.utf16.count, area: CGRect(x: x, y: 0, width: width, height: 22)))
                x += width + (isDense ? 0 : 7)
            }
            let line = SeenLine(text: text, area: CGRect(x: 78, y: 0, width: x - 78, height: 22), confidence: 1) { [words] in words }
            let block = ArrangedBlock(kind: .button, cell: nil, lines: [0], text: text)
            return PieceCutter(seen: [line], blocks: [block]).pieces(of: block).first?.text
        }
        let toolbar: [(String, CGFloat)] = [("Show", 67), ("Toolbar", 91)], dense: [(String, CGFloat)] = ["顯", "示", "工", "具", "列"].map { ($0, 26) }
        #expect(text("v", step: 36, toolbar) == "Show Toolbar" && text("v", step: 21, toolbar) == "v Show Toolbar")
        // A battery is no mouth, but there are words that begin with one. The same with a Latin letter.
        #expect(text("口", step: 60, dense) == "顯示工具列" && text("口", step: 26, dense) == "口顯示工具列")
        #expect(text("V", step: 36, dense) == "顯示工具列" && text("T", step: 17, dense) == "T顯示工具列")
        #expect(text("A", step: 36, toolbar) == "A Show Toolbar")
        // Kana are narrower than characters, and the last box ends with the ink.
        #expect(text("完", step: 25, ["了", "し", "ま", "し", "た"].map { ($0, 19) }) == "完了しました" && text("藍", step: 33, [("色", 23)]) == "藍色")
        #expect(text("Q", step: 38, ["搜", "索"].map { ($0, 30) }) == "搜索")
    }

    /// Privacy & Security in the system settings, where the hand in front of it was taken for a part of the first word.
    @Test func anIconInTheBoxOfAWordIsNotATheText() {
        func line(_ first: CGFloat, _ last: CGFloat) -> CGRect? {
            let words = [("Privacy", first), ("&", 21), ("Security", last)]
            var seen: [SeenWord] = [], text = "", x: CGFloat = 200 - first
            for (word, width) in words {
                if !text.isEmpty { text += " " }
                seen.append(SeenWord(range: text.utf16.count..<text.utf16.count + word.utf16.count, area: CGRect(x: x, y: 0, width: width, height: 53)))
                text += word
                x += width + 4
            }
            let line = SeenLine(text: text, area: .around(seen.map(\.area)), confidence: 1) { [seen] in seen }
            let block = ArrangedBlock(kind: .button, cell: nil, lines: [0], text: text)
            return PieceCutter(seen: [line], blocks: [block]).pieces(of: block).first.flatMap { $0.text == text ? $0.lines.first : nil }
        }
        #expect(line(90, 108)?.minX == 110 && line(90, 108)?.maxX == 337)
        #expect((98...112).contains(line(148, 108)?.minX ?? 0) && line(148, 108)?.maxX == 337)
        #expect(line(90, 170)?.minX == 110 && (330...342).contains(line(90, 170)?.maxX ?? 0))
    }

    /// A line whose words are where reading has found them.
    private func latin(_ words: [(text: String, x: CGFloat, width: CGFloat)], letterHeight: @escaping (CGRect) -> CGFloat? = { _ in nil }) -> Piece? {
        var seen: [SeenWord] = [], text = ""
        for word in words {
            if !text.isEmpty { text += " " }
            let start = text.utf16.count
            text += word.text
            seen.append(SeenWord(range: start..<text.utf16.count, area: CGRect(x: word.x, y: 62, width: word.width, height: 54)))
        }
        let line = SeenLine(text: text, area: .around(seen.map(\.area)), confidence: 1) { [seen] in seen }
        let block = ArrangedBlock(kind: .paragraph, cell: nil, lines: [0], text: text)
        return PieceCutter(seen: [line], blocks: [block], letterHeight: letterHeight).pieces(of: block).first
    }

    /// The way macOS 27 has seen them, with the number nearly twice as large as the words. Half of it would stay beside the translation.
    @Test func aNumberInALargerFontIsNoIcon() {
        let total = latin([("Total", 58, 60), ("amount", 124, 87), ("$1,299.00", 217, 230)])
        #expect(total?.text == "Total amount $1,299.00" && total?.lines == [CGRect(x: 58, y: 62, width: 389, height: 54)])
        let count = latin([("1,284", 60, 104), ("followers", 169, 101)])
        #expect(count?.text == "1,284 followers" && count?.lines == [CGRect(x: 60, y: 62, width: 210, height: 54)])
    }

    /// The box of a word is as high as the whole line, so only the picture can tell a larger font from an icon.
    @Test func aWordInALargerFontIsNoIcon() {
        let words: [(text: String, x: CGFloat, width: CGFloat)] = [
            ("FREE", 41, 127), ("shipping", 171, 107), ("on", 281, 27), ("all", 311, 32), ("orders", 346, 75),
        ]
        let large = latin(words) { $0.minX < 171 ? 33 : 18 }, usual = latin(words) { _ in 18 }
        #expect(large?.lines.first?.minX == 41 && (95...112).contains(usual?.lines.first?.minX ?? 0))
        // Without a high letter among them small ones are measured in the place of capitals.
        let small: [(text: String, x: CGFloat, width: CGFloat)] = [("now", 60, 99), ("in", 167, 22), ("stores", 196, 77)]
        let news = latin(small) { $0.minX < 167 ? 27 : 18 }, icon = latin(small) { $0.minX < 167 ? 13.5 : 18 }
        #expect(news?.lines.first?.minX == 60 && (98...116).contains(icon?.lines.first?.minX ?? 0))
    }

    @Test func lettersAreMeasuredInThePicture() throws {
        let page = try picture(width: 620, height: 160) { context in
            try context.write("FREE", x: 60, y: 60, size: 52)
            try context.write("shipping on all orders", x: 210, y: 60, size: 26)
        }
        let region = PixelRect(x: 0, y: 0, width: 620, height: 160)
        // Reading gives both of them the height of the line.
        let large = try #require(page.letterHeight(in: CGRect(x: 60, y: 50, width: 118, height: 62), of: region, scale: 2))
        let small = try #require(page.letterHeight(in: CGRect(x: 208, y: 50, width: 242, height: 62), of: region, scale: 2))
        #expect(large > 1.7 * small && large < 2.3 * small)
        #expect(page.letterHeight(in: CGRect(x: 500, y: 4, width: 80, height: 30), of: region, scale: 2) == nil)
    }

    /// The arrow above "Reply" is no word, but the days of a week are.
    @Test func anIconAboveALabelIsNoWord() {
        func icons(_ signs: [(String, Double)]) -> Set<Int> {
            let lines = signs.enumerated().map { index, sign in
                SeenLine(text: sign.0, area: CGRect(x: CGFloat(index) * 90, y: 0, width: 38, height: 32), confidence: sign.1) { [] }
            }
            return IconFinder.icons(in: lines.map { Piece(kind: .button, text: $0.text, area: $0.area, lines: [$0.area]) }, lines)
        }
        #expect(icons([("分", 0.3), ("是", 1), ("面", 0.3), ("回覆", 0.3)]) == [0, 2])
        #expect(icons("日一二三四五六".map { (String($0), 0.3) }).isEmpty)
        // A flag that reading is sure to be a P.
        func piece(_ text: String, _ area: CGRect) -> Piece { Piece(kind: .button, text: text, area: area, lines: [area]) }
        let flag = [piece("P", CGRect(x: 100, y: 30, width: 36, height: 38)), piece("Flag", CGRect(x: 92, y: 90, width: 52, height: 26))]
        #expect(IconFinder.icons(in: flag, []) == [0])
    }

    @Test func linesOfAProgramTellAboutEachOther() {
        let lines = [
            MadeLine("import AppKit", x: 100, y: 0), MadeLine("final class Panel: NSPanel {", x: 100, y: 80),
            MadeLine("return", x: 160, y: 120), MadeLine("orderFront()// Stays in front", x: 160, y: 160), MadeLine("}", x: 100, y: 200),
            MadeLine("Copy", x: 160, y: 240), MadeLine("return", x: 100, y: 900),
        ]
        let seen = lines.compactMap { $0.seen(in: CGRect(x: 0, y: 0, width: 4000, height: 4000)) }
        // Empty lines and indentations have made blocks of their own out of them.
        let blocks = seen.enumerated().map { ArrangedBlock(kind: .button, cell: nil, lines: [UInt32($0.offset)], text: $0.element.text) }
        let cutter = PieceCutter(seen: seen, blocks: blocks), pieces = blocks.flatMap { cutter.pieces(of: $0) }
        #expect(pieces.map(\.isKept) == [true, true, true, false, true, false, false])
        #expect(pieces[3].text == "Stays in front" && pieces[3].lines[0].minX > 160 + 15 * 14)
    }

    @Test func turnedTextHasNoPlace() {
        func piece(_ text: String, _ area: CGRect, slant: Double) -> Piece? {
            let line = SeenLine(text: text, area: area, confidence: 1, slant: slant) { [] }
            let block = ArrangedBlock(kind: .paragraph, cell: nil, lines: [0], text: text)
            return PieceCutter(seen: [line], blocks: [block]).pieces(of: block).first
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

    /// "return name" and "name = 5" were found to be code by the lines around them. The others were kept because of the glossary.
    @Test func codeStaysWhateverWordsItHas() {
        var first = page("return name", "name = 5", "name", "Aurora 2.0", "Aurora!", "Are you sure you want to delete this file?")
        for index in 0..<5 { first.blocks[index].isKept = true }
        let words = Glossary([.init(word: "name", translation: "名稱"), .init(word: "Aurora", translation: "極光")])
        let again = maker(glossary: words).page(from: first)
        #expect(again.blocks.map(\.isKept) == [true, true, false, false, false, false])
    }

    /// An address that goes on in the next line is in the text of no block.
    @Test func contactsAreKnownAsLongAsThePageIs() {
        let contacts = [CGRect(x: 120, y: 0, width: 80, height: 30), CGRect(x: 0, y: 40, width: 60, height: 30)]
        let card = CGRect(x: 0, y: 90, width: 90, height: 30)
        let secrets = [FoundSecret(kind: .email, areas: contacts), FoundSecret(kind: .card, areas: [card])]
        let first = maker().page(of: Findings(lines: [], arrangement: Arrangement(blocks: [], text: "", layout: ""), secrets: secrets))
        let later = maker("ja").page(from: first)
        #expect(first.contacts == contacts && later.contacts == contacts)
        #expect(Refinement.material(of: later, secrets: .ask, isOnThisMac: false)?.covered == nil)
        #expect(Refinement.material(of: later, secrets: .cover, isOnThisMac: false)?.covered == [card] + contacts)
        #expect(Refinement.material(of: later, secrets: .ask, isOnThisMac: true)?.covered == contacts)
    }

    @Test func onlyWhatIsConfidentialIsReported() {
        let secrets = FoundSecret.Kind.allCases.map { FoundSecret(kind: $0, areas: [.zero]) }
        let page = maker().page(of: Findings(lines: [], arrangement: Arrangement(blocks: [], text: "", layout: ""), secrets: secrets))
        #expect(page.blocks.isEmpty && page.source == nil && Set(page.secrets.map(\.kind)) == [.card, .key])
    }
}
