import CoreGraphics
import CoreText
import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
import Testing
@testable import ReaderKit

/// Translates with a list, and remembers what it was asked for.
private final class ListedWords: WordTranslating, Sendable {
    struct Call: Equatable, Sendable {
        let source: String
        let target: String
        let texts: [String]
    }

    private let list: [String: String]
    private let problems: [String: TranslationProblem]
    private let delay: Duration
    private let calls = Mutex<[Call]>([])

    init(_ list: [String: String], problems: [String: TranslationProblem] = [:], delay: Duration = .zero) {
        self.list = list
        self.problems = problems
        self.delay = delay
    }

    var asked: [Call] { calls.withLock { $0 } }

    func translate(
        _ texts: [NumberedText], from source: String, to target: String, onResult: @escaping @Sendable (NumberedText) async -> Void
    ) async -> TranslationProblem? {
        calls.withLock { $0.append(Call(source: source, target: target, texts: texts.map(\.text))) }
        if let problem = problems[source] { return problem }
        try? await Task.sleep(for: delay)
        for text in texts { if let translation = list[text.text] { await onResult(NumberedText(id: text.id, text: translation)) } }
        return nil
    }
}

/// Stands for a model: the first list is for the first request, and so on.
private final class ListedModel: TextRefining, Sendable {
    private let lists: [[String: String]]
    private let problem: ModelProblem?
    private let refused: Set<ModelWish>
    private let requests = Mutex<[[TranslationBlock]]>([])
    private let seen = Mutex<[Bool]>([])

    init(_ lists: [String: String]..., problem: ModelProblem? = nil, refused: Set<ModelWish> = []) {
        self.lists = lists
        self.problem = problem
        self.refused = refused
    }

    var asked: [[TranslationBlock]] { requests.withLock { $0 } }
    /// Whether there was a picture, for every question.
    var pictures: [Bool] { seen.withLock { $0 } }

    func translate(
        _ blocks: [TranslationBlock], of picture: ModelPicture?, onItems: @escaping @Sendable ([TranslationItem]) async -> Void
    ) async -> ModelTranslator.Outcome {
        seen.withLock { $0.append(picture != nil) }
        let number = requests.withLock { requests -> Int in
            requests.append(blocks)
            return requests.count - 1
        }
        guard lists.indices.contains(number) else { return ModelTranslator.Outcome(problem: problem, refused: refused) }
        await onItems(blocks.compactMap { block in lists[number][block.text].map { TranslationItem(id: block.id, text: $0) } })
        return ModelTranslator.Outcome(problem: problem, refused: refused)
    }
}

/// Everything that has happened during a translation.
private final class Events: Sendable {
    private let all = Mutex<[TranslationEvent]>([])

    func note(_ event: TranslationEvent) { all.withLock { $0.append(event) } }

    var pages: [TranslationPage] {
        all.withLock { events in
            events.compactMap { event -> TranslationPage? in
                guard case .page(let page) = event else { return nil }
                return page
            }
        }
    }

    var lettered: [(atlas: Bitmap, block: LetteredBlock)] {
        all.withLock { events in
            events.flatMap { event -> [(atlas: Bitmap, block: LetteredBlock)] in
                guard case .lettered(let atlas, let blocks) = event else { return [] }
                return blocks.map { (atlas: atlas, block: $0) }
            }
        }
    }

    var isPageFirst: Bool { all.withLock { if case .page? = $0.first { true } else { false } } }
    var hasRefined: Bool { all.withLock { $0.contains { if case .refining = $0 { true } else { false } } } }

    /// By block, the last ones only.
    var texts: [Int: String] { Dictionary(lettered.map { ($0.block.id, $0.block.text) }) { $1 } }
}

/// A picture of which every text is known, so that nobody has to read it.
private struct MadePage {
    private var blocks: [PageBlock] = []
    private var lines: [(text: String, place: CGPoint, size: CGFloat)] = []

    /// `x` is where the text begins and `y` the line it stands on, in pixels from the top left corner.
    mutating func write(_ text: String, x: CGFloat, y: CGFloat, size: CGFloat = 28, kind: TextBlock.Kind = .paragraph) {
        let font = CTFontCreateUIFontForLanguage(.system, size, nil)!
        let line = CTLineCreateWithAttributedString(CFAttributedStringCreate(nil, text as CFString, [kCTFontAttributeName: font] as CFDictionary)!)
        let box = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        let area = CGRect(x: x + box.minX, y: y - box.maxY, width: box.width, height: box.height).insetBy(dx: -2, dy: -2)
        blocks.append(PageBlock(id: blocks.count + 1, kind: kind, text: text, area: area, lines: [area], language: nil, isKept: false))
        lines.append((text, CGPoint(x: x, y: y), size))
    }

    func page(secrets: [FoundSecret] = []) -> TranslationPage { TranslationPage(blocks: blocks, target: "zh-Hant", secrets: secrets) }

    func picture(width: Int = 800, height: Int = 400) throws -> Bitmap {
        try ReaderKitTests.picture(width: width, height: height) { context in
            for line in lines { try context.write(line.text, x: line.place.x, y: CGFloat(height) - line.place.y, size: line.size) }
        }
    }

    subscript(id: Int) -> PageBlock { blocks[id - 1] }
}

extension Bitmap {
    /// The picture with translations over it, the way the app shows them.
    fileprivate func showing(_ lettered: [(atlas: Bitmap, block: LetteredBlock)]) throws -> Bitmap {
        let result = try #require(copy())
        for (atlas, block) in lettered where !block.area.isEmpty {
            let pixels = atlas.colors(in: block.place)
            result.write { bytes, stride in
                for (index, color) in pixels.enumerated() where color >> 24 > 0 {
                    let x = Int(block.area.minX) + index % Int(block.area.width), y = Int(block.area.minY) + index / Int(block.area.width)
                    let place = bytes + y * stride + x * 4, below = place.load(as: UInt32.self), rest = 255 - (color >> 24)
                    var mixed: UInt32 = 0
                    for shift: UInt32 in [0, 8, 16, 24] {
                        let channel = (color >> shift & 0xFF) + (below >> shift & 0xFF) * rest / 255
                        mixed |= min(channel, 255) << shift
                    }
                    place.storeBytes(of: mixed, as: UInt32.self)
                }
            }
        }
        return result
    }

    /// Row by row.
    fileprivate func colors(in area: CGRect) -> [UInt32] {
        let part = PixelRect(x: Int(area.minX), y: Int(area.minY), width: Int(area.width), height: Int(area.height))
        return read(part) { image in
            (0..<image.height).flatMap { y in (0..<image.width).map { image.data.load(fromByteOffset: y * image.stride + $0 * 4, as: UInt32.self) } }
        }
    }
}

@Suite(.timeLimit(.minutes(1))) struct PictureTranslatorTests {
    private let events = Events()

    private func job(_ page: TranslationPage, _ change: (inout TranslateJob) -> Void = { _ in }) -> TranslateJob {
        var job = TranslateJob(region: CGRect(x: 0, y: 0, width: 800, height: 400), scale: 2, target: "zh-Hant", second: "en", page: page)
        change(&job)
        return job
    }

    private func translate(
        _ picture: Bitmap, _ job: TranslateJob, _ words: ListedWords, _ model: ListedModel = ListedModel()
    ) async throws -> TranslationOutcome {
        try await PictureTranslator(words: words) { _, _, _, _ in model }.translate(picture, job: job) { [events] in events.note($0) }
    }

    @Test func translationsTakeThePlaceOfTheOriginals() async throws {
        var made = MadePage()
        made.write("Are you sure you want to delete this file?", x: 40, y: 80, size: 32, kind: .heading)
        made.write("https://example.com/help", x: 40, y: 140)
        made.write("Delete the file", x: 40, y: 200, kind: .button)
        let picture = try made.picture(), words = ListedWords(["Are you sure you want to delete this file?": "好", "Delete the file": "刪除檔案"])
        let outcome = try await translate(picture, job(made.page()), words)
        #expect(outcome == TranslationOutcome() && events.isPageFirst && events.pages.count == 1 && !events.hasRefined)
        #expect(events.pages.first?.blocks.map(\.isKept) == [false, true, false] && events.pages.first?.source == "en")
        #expect(events.texts == [1: "好", 3: "刪除檔案"] && events.lettered.allSatisfy { $0.block.origin == .system && !$0.block.isTruncated })

        for (atlas, block) in events.lettered {
            #expect(block.area == block.area.integral && block.area.size == block.place.size && !block.area.isEmpty)
            #expect(CGRect(origin: .zero, size: picture.size).contains(block.area) && CGRect(origin: .zero, size: atlas.size).contains(block.place))
        }
        let shown = try picture.showing(events.lettered), blank = try MadePage().picture()
        // The address is untouched, and behind the only character of the title there is nothing but paper.
        #expect(shown.colors(in: made[2].area) == picture.colors(in: made[2].area))
        let rest = CGRect(x: 100, y: 40, width: 700, height: 60)
        #expect(shown.colors(in: rest) == blank.colors(in: rest) && picture.colors(in: rest) != blank.colors(in: rest))
        // The translation is as dark as the original was, and where that was.
        let button = shown.colors(in: made[3].area.integral)
        #expect(button.contains { $0 & 0xFF < 40 })
    }

    @Test func simplifiedChineseNeedsNoEngine() async throws {
        var made = MadePage()
        made.write("打开软件设置", x: 40, y: 80)
        made.write("在这台电脑上选择要保存的文件夹", x: 40, y: 140)
        let words = ListedWords([:]), model = ListedModel()
        let outcome = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, words, model)
        #expect(outcome.problem == nil && !outcome.isRefined && words.asked.isEmpty && model.asked.isEmpty)
        #expect(events.texts[1] == "開啟軟體設定" && events.lettered.allSatisfy { $0.block.origin == .dictionary })
        #expect(events.pages.first?.source == "zh-Hans")
    }

    /// "2." right in front of a text, the way people in China write it. The box of the text begins a pixel before its first character.
    @Test func aNumberStaysInFrontOfItsText() async throws {
        var made = MadePage()
        made.write("2.选择文件夹", x: 40, y: 80, size: 26)
        let picture = try made.picture(), whole = made[1].area
        var page = made.page()
        page.blocks[0].text = "选择文件夹"
        page.blocks[0].area = CGRect(x: 61, y: whole.minY, width: whole.maxX - 61, height: whole.height)
        page.blocks[0].lines = [page.blocks[0].area]
        page.blocks[0].mark = CGRect(x: whole.minX, y: whole.minY, width: 61 - whole.minX, height: whole.height)
        _ = try await translate(picture, job(page), ListedWords([:]))
        #expect(events.texts == [1: "選擇資料夾"])
        let shown = try picture.showing(events.lettered), number = CGRect(x: 38, y: whole.minY, width: 21, height: whole.height).integral
        #expect(shown.colors(in: number) == picture.colors(in: number))
        let rest = CGRect(x: 62, y: whole.minY, width: 90, height: whole.height).integral
        #expect(shown.colors(in: rest) != picture.colors(in: rest))
    }

    @Test func missingLanguagesDoNotStopTheOthers() async throws {
        var made = MadePage()
        made.write("Are you sure you want to delete this file?", x: 40, y: 80)
        made.write("設定を開くと表示されます", x: 40, y: 140)
        let problem = TranslationProblem.missingLanguages(source: "ja", target: "zh-Hant")
        let words = ListedWords(["Are you sure you want to delete this file?": "確定要刪除這個檔案嗎？"], problems: ["ja": problem])
        let outcome = try await translate(try made.picture(), job(made.page()), words)
        #expect(outcome.problem == problem && events.texts == [1: "確定要刪除這個檔案嗎？"])
        #expect(Set(words.asked.map(\.source)) == ["en", "ja"])
    }

    @Test func aLostMarkerGetsASecondChance() async throws {
        var made = MadePage()
        made.write("Press ⌘C to copy this file", x: 40, y: 80)
        made.write("Open the file README.md", x: 40, y: 140)
        let words = ListedWords([
            "Press ⟦1⟧ to copy this file": "按鍵拷貝這個檔案", "Press ⌘C to copy this file": "按 ⌘C 拷貝這個檔案",
            "Open the file ⟦1⟧": "開啟檔案", "Open the file README.md": "開啟讀我檔案",
        ])
        let outcome = try await translate(try made.picture(), job(made.page()), words)
        #expect(words.asked.count == 2 && outcome.problem == nil)
        // What is still not in the translation stays as it was.
        #expect(events.texts == [1: "按⌘C拷貝這個檔案"])
    }

    // MARK: Models

    private static let access = ModelAccess(.openAI, .responses, endpoint: "https://api.example.com/v1", model: ModelChoice(id: "m"))

    private var twoTexts: MadePage {
        var made = MadePage()
        made.write("Are you sure you want to delete this file?", x: 40, y: 80)
        made.write("Delete the file", x: 40, y: 200, kind: .button)
        return made
    }

    private let system = ListedWords(["Are you sure you want to delete this file?": "你確定要刪除這個檔案嗎？", "Delete the file": "刪除檔案"])

    @Test func aModelFindsBetterWords() async throws {
        let made = twoTexts, model = ListedModel(["Are you sure you want to delete this file?": "要刪除這個檔案嗎？", "Delete the file": "刪除檔案"])
        let outcome = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, system, model)
        #expect(outcome.isRefined && outcome.modelProblem == nil && events.hasRefined)
        #expect(events.texts == [1: "要刪除這個檔案嗎？", 2: "刪除檔案"] && events.lettered.last { $0.block.id == 1 }?.block.origin == .model)
        // There is no new picture for the same words.
        #expect(events.lettered.count { $0.block.id == 2 } == 1)
        let blocks = try #require(model.asked.first)
        #expect(blocks.map(\.id) == [1, 2] && blocks.map(\.kind) == [.paragraph, .button] && blocks.allSatisfy { $0.maxChars > 3 })
    }

    @Test func whateverFailsTheResultsStay() async throws {
        let made = twoTexts, model = ListedModel(["Delete the file": "刪掉檔案"], problem: .noCredit)
        let outcome = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, system, model)
        #expect(!outcome.isRefined && outcome.modelProblem == .noCredit && outcome.problem == nil)
        #expect(events.texts == [1: "你確定要刪除這個檔案嗎？", 2: "刪掉檔案"])
    }

    /// There is hardly any room beside the second text and below it.
    private var crowded: MadePage {
        var made = MadePage()
        made.write("Are you sure you want to delete this file?", x: 40, y: 80)
        made.write("Delete", x: 40, y: 200, kind: .button)
        made.write("https://example.com", x: 136, y: 200)
        made.write("https://example.org", x: 40, y: 236)
        return made
    }

    private let long = "把這個檔案從這台電腦上永遠刪除並且不再詢問"

    @Test func aModelIsAskedForShorterWords() async throws {
        let made = crowded, words = ListedWords(["Are you sure you want to delete this file?": "確定嗎？", "Delete": "移除"])
        let model = ListedModel(["Are you sure you want to delete this file?": "要刪除嗎？", "Delete": long], ["Delete": "刪除"])
        let outcome = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, words, model)
        #expect(outcome.isRefined && events.texts[2] == "刪除" && !events.lettered.contains { $0.block.isTruncated })
        #expect(model.asked.count == 2 && model.asked[1].map(\.id) == [2] && model.asked[1][0].maxChars < model.asked[0][1].maxChars)
    }

    /// On a large screen a model may be done before this Mac is.
    @Test(arguments: [0, 500]) func wordsThatDoNotFitGiveWayToOthers(delay: Int) async throws {
        let list = ["Are you sure you want to delete this file?": "確定嗎？", "Delete": "移除"], made = crowded
        let words = ListedWords(list, delay: .milliseconds(delay))
        let model = ListedModel(["Are you sure you want to delete this file?": "要刪除嗎？", "Delete": long])
        let outcome = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, words, model)
        #expect(outcome.isRefined && model.asked.count == 2 && events.texts == [1: "要刪除嗎？", 2: "移除"])
        #expect(!events.lettered.contains { $0.block.isTruncated })
    }

    @Test func withoutOthersTheyAreCutOff() async throws {
        let made = crowded, model = ListedModel(["Delete": long])
        _ = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, ListedWords([:]), model)
        #expect(events.texts == [2: long] && events.lettered.last?.block.isTruncated == true)
    }

    /// What an earlier job has put into the picture is only known to the app.
    @Test(arguments: [[1, 2], []]) func onlyBetterWordsReplaceThoseOfAnEarlierJob(lettered: [Int]) async throws {
        let original = "Are you sure you want to delete this file?", made = crowded, model = ListedModel([original: original, "Delete": long])
        _ = try await translate(try made.picture(), job(made.page()) {
            $0.model = Self.access
            $0.onlyModel = true
            $0.lettered = lettered
        }, ListedWords([:]), model)
        // The first text is to be seen again. For the second one, words that are cut off are only better than none.
        #expect(events.texts == (lettered.isEmpty ? [1: original, 2: long] : [1: original]))
        #expect(events.lettered.filter { $0.block.id == 1 }.allSatisfy { $0.block.area.isEmpty })
    }

    @Test(arguments: [0, 500]) func aModelMayLeaveATextAsItIs(delay: Int) async throws {
        let made = twoTexts, words = ListedWords(["Delete the file": "刪除檔案"], delay: .milliseconds(delay))
        let model = ListedModel(["Delete the file": "Delete the file"])
        _ = try await translate(try made.picture(), job(made.page()) { $0.model = Self.access }, words, model)
        // The original is to be seen again, if it ever was gone.
        let last = events.lettered.last { $0.block.id == 2 }?.block
        #expect(last == nil || (last?.area.isEmpty == true && last?.text == "Delete the file"))
    }

    @Test func cardNumbersStayOnThisMac() async throws {
        let made = twoTexts, picture = try made.picture(), model = ListedModel()
        let secrets = [
            FoundSecret(kind: .card, areas: [made[2].area]), FoundSecret(kind: .key, areas: [CGRect(x: 700, y: 300, width: 40, height: 20)]),
        ]
        let asking = try await translate(picture, job(made.page(secrets: secrets)) { $0.model = Self.access }, system, model)
        #expect(asking.secrets == 2 && !asking.isRefined && model.asked.isEmpty && !events.hasRefined && events.texts.count == 2)
        // Once the user agrees, everything goes but the texts that touch them.
        let covering = try await translate(picture, job(made.page(secrets: secrets)) {
            $0.model = Self.access
            $0.secrets = .cover
        }, system, model)
        #expect(covering.secrets == 0 && model.asked.map { $0.map(\.id) } == [[1]])
        // Nothing leaves this Mac with a model on it.
        let local = ModelAccess(.ollama, .chat, endpoint: "http://localhost:11434/v1", model: ModelChoice(id: "m")), another = ListedModel()
        let here = try await translate(picture, job(made.page(secrets: secrets)) { $0.model = local }, system, another)
        #expect(here.secrets == 0 && another.asked.map { $0.map(\.id) } == [[1, 2]])
    }

    @Test func aPictureOnlyGoesToAModelThatLooksAtIt() async throws {
        let made = twoTexts, picture = try made.picture()
        var blind = Self.access, unwanted = Self.access, wiser = Self.access
        blind.model.traits.sees = false
        unwanted.options.sendsPicture = false
        wiser.model.traits.refuse([.image])
        for (access, expected) in [(Self.access, true), (blind, false), (unwanted, false), (wiser, false)] {
            let model = ListedModel(refused: [.temperature])
            let outcome = try await translate(picture, job(made.page()) { $0.model = access }, system, model)
            #expect(model.pictures == [expected] && outcome.refused == [.temperature])
        }
    }

    /// Nobody pays twice for the same words.
    @Test func whatIsFinishedIsNotAskedAgain() async throws {
        let made = twoTexts, model = ListedModel(["Delete the file": "刪除檔案"])
        _ = try await translate(try made.picture(), job(made.page()) {
            $0.model = Self.access
            $0.onlyModel = true
            $0.finished = [1]
        }, ListedWords([:]), model)
        #expect(model.asked.map { $0.map(\.id) } == [[2]])
    }

    @Test func onlyTheModelIsAskedAgain() async throws {
        let made = twoTexts, words = ListedWords([:]), model = ListedModel(["Delete the file": "刪除檔案"])
        _ = try await translate(try made.picture(), job(made.page()) {
            $0.model = Self.access
            $0.onlyModel = true
        }, words, model)
        #expect(words.asked.isEmpty && events.texts == [2: "刪除檔案"])
    }

    // MARK: Ends

    @Test func nothingToDoIsSaidAtOnce() async throws {
        let empty = try await translate(try MadePage().picture(), job(MadePage().page()), system)
        #expect(empty.problem == .noText && events.lettered.isEmpty)
        var numbers = MadePage()
        numbers.write("1,234.50", x: 40, y: 80)
        let outcome = try await translate(try numbers.picture(), job(numbers.page()), system)
        #expect(outcome.problem == .nothingToDo && system.asked.isEmpty)
    }

    @Test func turnedTextIsTranslatedButNotWritten() async throws {
        let made = twoTexts
        var page = made.page()
        page.blocks[0].lines = []
        let outcome = try await translate(try made.picture(), job(page), system)
        let turned = events.lettered.first { $0.block.id == 1 }?.block
        #expect(outcome.problem == nil && turned?.area.isEmpty == true && turned?.text == "你確定要刪除這個檔案嗎？")
    }

    @Test func everythingStopsWithTheTask() async throws {
        struct Endless: WordTranslating {
            func translate(
                _ texts: [NumberedText], from source: String, to target: String, onResult: @escaping @Sendable (NumberedText) async -> Void
            ) async -> TranslationProblem? {
                try? await Task.sleep(for: .seconds(600))
                return .failed
            }
        }
        let made = twoTexts, picture = try made.picture(), job = job(made.page())
        let translation = Task { [events] in try await PictureTranslator(words: Endless()).translate(picture, job: job) { events.note($0) } }
        while events.pages.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        translation.cancel()
        await #expect(throws: CancellationError.self) { try await translation.value }
        #expect(events.lettered.isEmpty)
    }

    @Test func wordsOfTheUserAreWrittenTheSameWay() async throws {
        let made = twoTexts, picture = try made.picture(), region = CGRect(x: 0, y: 0, width: 800, height: 400)
        let job = LetterJob(region: region, scale: 2, page: made.page(), texts: [2: "移到垃圾桶", 9: "沒有這一塊"])
        let (atlas, blocks) = try await PictureTranslator().letter(picture, job: job)
        #expect(blocks.map(\.id) == [2] && blocks[0].text == "移到垃圾桶" && blocks[0].origin == .user && !blocks[0].isTruncated)
        let shown = try picture.showing([(atlas, blocks[0])])
        #expect(shown.colors(in: made[1].area) == picture.colors(in: made[1].area))
        #expect(shown.colors(in: made[2].area) != picture.colors(in: made[2].area))
        let nothing = try await PictureTranslator().letter(picture, job: LetterJob(region: region, scale: 2, page: made.page(), texts: [:]))
        #expect(nothing.blocks.isEmpty)
    }
}

@Suite struct CheckedTranslationTests {
    private let region = CGRect(x: 0, y: 0, width: 64, height: 40)

    private func check(_ page: TranslationPage?, target: String = "zh-Hant", source: String? = nil, model: ModelAccess? = nil) throws {
        let surface = try pixels(width: 64, height: 40) { _, _ in 0 }.surface
        let job = TranslateJob(region: region, scale: 2, target: target, second: "en", source: source, model: model, page: page)
        _ = try CheckedTranslation(job, of: surface)
    }

    private func page(_ area: CGRect, id: Int = 1, text: String = "Save", language: String? = nil, count: Int = 1) -> TranslationPage {
        let blocks = (0..<count).map { number in
            PageBlock(id: id + number, kind: .button, text: text, area: area, lines: [area], language: language, isKept: false)
        }
        return TranslationPage(blocks: blocks, target: "zh-Hant")
    }

    @Test func takesWhatTheAppSends() throws {
        try check(nil)
        try check(page(region, language: "en"), source: "ja", model: ModelAccess(.openAI, .chat, endpoint: "https://example.com", model: ModelChoice(id: "m")))
        try check(page(CGRect(x: -0.5, y: 0, width: 65, height: 40.5), count: CheckedTranslation.mostBlocks))
    }

    @Test func refusesEverythingElse() {
        let outside = [
            CGRect(x: 60, y: 0, width: 10, height: 10), CGRect(x: -9, y: 0, width: 10, height: 10), CGRect(x: 0, y: 0, width: CGFloat.nan, height: 1),
            CGRect(x: 0, y: 0, width: -5, height: 5), .infinite, CGRect(x: 1e300, y: 0, width: 1, height: 1),
        ]
        for area in outside { #expect(throws: ReaderError.badInput) { try check(page(area)) } }
        #expect(throws: ReaderError.badInput) { try check(page(region, id: -1)) }
        #expect(throws: ReaderError.badInput) { try check(page(region, language: "e n")) }
        #expect(throws: ReaderError.badInput) { try check(page(region, count: CheckedTranslation.mostBlocks + 1)) }
        #expect(throws: ReaderError.badInput) { try check(page(region, text: String(repeating: "a", count: CheckedTranslation.mostLetters + 1))) }
        #expect(throws: ReaderError.badInput) { try check(nil, target: "") }
        #expect(throws: ReaderError.badInput) { try check(nil, source: "../x") }
        let much = String(repeating: "k", count: 9_000)
        for long in [
            ModelAccess(.custom, .chat, endpoint: "https://example.com", key: much),
            ModelAccess(.custom, .chat, endpoint: "https://example.com", model: ModelChoice(id: much)),
            ModelAccess(.custom, .chat, endpoint: "https://example.com", options: ModelOptions(extras: much)),
        ] { #expect(throws: ReaderError.badInput) { try check(nil, model: long) } }
        var double = page(region, count: 2)
        double.blocks[1].id = double.blocks[0].id
        #expect(throws: ReaderError.badInput) { try check(double) }
        var contact = page(region), mark = page(region)
        contact.contacts = [CGRect(x: 60, y: 0, width: 10, height: 10)]
        mark.blocks[0].mark = CGRect(x: -9, y: 0, width: 5, height: 10)
        for wrong in [contact, mark] { #expect(throws: ReaderError.badInput) { try check(wrong) } }
    }

    @Test(.timeLimit(.minutes(1))) func nonsenseGetsNoAnswer() async {
        let session = ReaderSession(queue: RequestQueue(lifetime: Lifetime(end: {})))
        for data in [Data("{}".utf8), Data(repeating: 0x20, count: 1 << 15)] {
            let answer = await withCheckedContinuation { (waiting: CheckedContinuation<Data?, Never>) in
                session.check(data) { waiting.resume(returning: $0) }
            }
            #expect(answer == nil)
        }
        let surface = try? pixels(width: 8, height: 8) { _, _ in 0 }.surface
        guard let surface else { return }
        let reason = await withCheckedContinuation { (waiting: CheckedContinuation<String?, Never>) in
            session.translate(surface, job: Data("{}".utf8), questions: nil, answers: nil) { waiting.resume(returning: $1) }
        }
        #expect(reason == "badInput")
    }
}
