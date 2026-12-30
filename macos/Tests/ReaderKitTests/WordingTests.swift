import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct PunctuationTests {
    @Test(arguments: [
        ("把 Aurora 指向任何資料夾, 它會重新建置.", "把Aurora指向任何資料夾，它會重新建置。"),
        ("下載大小約 12 MB.", "下載大小約12 MB。"), ("真的要刪除嗎?", "真的要刪除嗎？"), ("載入中...", "載入中…"),
        ("時間: 12:30, 共 1,234 個", "時間：12:30，共1,234個"), ("檔案 (3 個)", "檔案（3個）"), ("請按 ⟦1⟧ , 再按 ⟦2⟧.", "請按⟦1⟧，再按⟦2⟧。"),
        ("選擇 \"儲存\"", "選擇「儲存」"), ("只有一個 \"", "只有一個 \""), ("Aurora 2.0", "Aurora 2.0"), ("第一行\n 第二行 ", "第一行\n第二行"),
    ]) func writesChineseTheWayPeopleDo(text: String, tidy: String) {
        #expect(Punctuation.tidied(text, language: "zh-Hant") == tidy)
    }

    @Test func otherLanguagesHaveOtherSigns() {
        #expect(Punctuation.tidied("設定, 保存.", language: "ja") == "設定、保存。")
        #expect(Punctuation.tidied("我有点擔心山路", language: "zh-Hant") == "我有點擔心山路" && Punctuation.tidied("点", language: "ja") == "点")
        #expect(Punctuation.tidied("选择 “保存”", language: "zh-Hans") == "选择“保存”")
        #expect(Punctuation.tidied("Name：Aurora，please  wait...", language: "en") == "Name: Aurora, please wait…")
        #expect(Punctuation.tidied("Hello, world (1.5 GB)", language: "en") == "Hello, world (1.5 GB)")
        #expect(Punctuation.tidied("“저장”을 선택하세요.", language: "ko") == "“저장”을 선택하세요.")
    }

    @Test func inchesAreNoQuotes() {
        #expect(Punctuation.quoted("24\" 或 27\" 的螢幕", language: "zh-Hant") == "24\" 或 27\" 的螢幕")
        #expect(Punctuation.quoted("27\" 的 \"工作\" 螢幕", language: "zh-Hant") == "27\" 的 「工作」 螢幕")
        #expect(Punctuation.quoted("選擇 \"第 2\"", language: "zh-Hant") == "選擇 「第 2」")
    }
}

@Suite struct PassageTests {
    private func block(_ text: String, id: Int = 1) -> PageBlock {
        PageBlock(id: id, kind: .paragraph, text: text, area: .zero, lines: [], language: "en", isKept: false)
    }

    private func passage(_ text: String, _ words: GlossaryWords) throws -> Passage {
        try #require(Passage.all(of: [block(text)], terms: words.terms)[0])
    }

    @Test func whatHasToStayComesBack() throws {
        let words = GlossaryWords(Glossary()), passage = try passage("Press ⌘C to open README.md", words)
        #expect(passage.marked == "Press ⟦1⟧ to open ⟦2⟧" && passage.kept == ["⌘C", "README.md"])
        #expect(passage.restored(from: "按 ⟦1⟧ 開啟 ⟦2⟧.", language: "zh-Hant") == "按⌘C開啟README.md。")
        #expect(passage.restored(from: "按 ⟦1⟧ 開啟", language: "zh-Hant") == nil)
        // Without markers the words have to be there themselves.
        #expect(passage.confirmed("按 ⌘C 開啟 README.md", language: "zh-Hant", words: words) == "按⌘C開啟README.md")
        #expect(passage.confirmed("按 ⌘C 開啟讀我檔案", language: "zh-Hant", words: words) == nil)
        #expect(passage.restored(from: " ⟦1⟧⟦2⟧ ", language: "zh-Hant") == "⌘CREADME.md")
    }

    @Test func theUsersWordsTakeTheirPlace() throws {
        let glossary = Glossary([.init(word: "Aurora"), .init(word: "Aurora Cloud", translation: "極光雲"), .init(word: "build", translation: "建置")])
        let words = GlossaryWords(glossary), passage = try passage("Aurora Cloud shows every build of Aurora", words)
        #expect(passage.kept == ["Aurora Cloud", "build", "Aurora"])
        #expect(passage.restored(from: "⟦1⟧ 顯示 ⟦3⟧ 的每次 ⟦2⟧", language: "zh-Hant", words: words) == "極光雲顯示Aurora的每次建置")
        #expect(words.translated("build builds rebuild build.") == "建置 builds rebuild 建置.")
        #expect(words.appear(in: "a build") && !words.appear(in: "Aurora"))
        // There is nothing left to translate in it.
        #expect(Passage.all(of: [block("Aurora Cloud"), block("https://example.com", id: 2)], terms: words.terms) == [nil, nil])
    }

    /// A file, a command and an address may have one of these words in them.
    @Test func whatStaysKeepsItsWords() throws {
        let words = GlossaryWords(Glossary([
            .init(word: "config", translation: "設定"), .init(word: "build", translation: "建置"), .init(word: "docs", translation: "文件"),
        ]))
        let passage = try passage("Open config.json and run `npm run build` to build https://example.com/docs/build", words)
        #expect(passage.kept == ["config.json", "`npm run build`", "build https://example.com/docs/build"])
        let translation = passage.restored(from: "打開 ⟦1⟧ 並用 ⟦2⟧ 來 ⟦3⟧", language: "zh-Hant", words: words)
        #expect(translation == "打開config.json並用`npm run build`來建置 https://example.com/docs/build")
        let plain = passage.confirmed(
            "打開 config.json 並用 `npm run build` 來 build https://example.com/docs/build", language: "zh-Hant", words: words)
        #expect(plain == "打開config.json並用 `npm run build` 來建置 https://example.com/docs/build")
        #expect(words.translated(kept: "build 1,234") == "建置 1,234" && words.translated(kept: "docs build") == "文件 建置")
    }

    /// A number and its unit are kept together.
    @Test func aUnitIsAWordAsWell() throws {
        let words = GlossaryWords(Glossary([.init(word: "oz", translation: "盎司")]))
        let passage = try passage("Add 8 oz of milk and 16oz of water", words)
        #expect(passage.kept == ["8 oz", "16oz"])
        #expect(passage.restored(from: "加入 ⟦1⟧ 牛奶和 ⟦2⟧ 水", language: "zh-Hant", words: words) == "加入8 盎司牛奶和16盎司水")
        #expect(words.translated(kept: "16 GB 8 oz oz.txt") == "16 GB 8 盎司 oz.txt")
    }

    @Test func noWordIsTakenApart() throws {
        let words = GlossaryWords(Glossary([
            .init(word: "Aurora Cloud"), .init(word: "Cloud", translation: "雲"), .init(word: "Air", translation: "輕薄版"),
        ]))
        #expect(words.translated("Aurora Cloud in the Cloud") == "Aurora Cloud in the 雲")
        let passage = try passage("Put the Air next to the Airtag", words)
        #expect(passage.kept == ["Air"])
        #expect(passage.confirmed("把 Airtag 放在 Air 旁邊", language: "zh-Hant", words: words) == "把Airtag放在輕薄版旁邊")
    }
}

@Suite struct LanguageFinderTests {
    @Test func aShortTextGoesByThePage() {
        let german = LanguageFinder(["Möchten Sie die Änderungen speichern? Die Datei wird nicht gelöscht.", "Export"])
        #expect(german.main == "de" && german.language(of: "Export") == "de")
        let english = LanguageFinder(["Are you sure you want to delete this file?", "Export"])
        #expect(english.main == "en" && english.language(of: "Export") == "en")
    }

    @Test func japaneseHasWordsWithoutAnyLetterOfItsOwn() {
        let page = LanguageFinder(["設定を開くとすべての項目が表示されます", "設定", "検索", "保存"])
        #expect(page.main == "ja" && page.language(of: "設定") == "ja" && page.language(of: "検索") == "ja")
        #expect(page.language(of: "Finder") == "en" && page.language(of: "설정을 엽니다") == "ko")
    }

    @Test func chineseIsWrittenInOneWayOnAPage() {
        let page = LanguageFinder(["请在设置里选择要保存的文件夹位置", "信息", "中文"])
        #expect(page.main == "zh-Hans" && page.language(of: "信息") == "zh-Hans" && page.language(of: "儲存檔案") == "zh-Hant")
        #expect(LanguageFinder(["螢幕截圖會留在這台電腦上"]).language(of: "信息") == "zh-Hant")
    }

    @Test func theUserKnowsBetter() {
        let page = LanguageFinder(["設定", "Open", "42"], chosen: "ja")
        #expect(page.main == "ja" && page.language(of: "設定") == "ja" && page.language(of: "Open") == "en")
    }

    @Test func nobodyCanTellWithoutLetters() {
        #expect(LanguageFinder([]).main == nil && LanguageFinder([]).language(of: "42") == nil)
    }
}
