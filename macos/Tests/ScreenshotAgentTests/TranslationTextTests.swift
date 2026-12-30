import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// What the bar says for everything that can happen.
@Suite struct TranslationStatusTests {
    private let used = TranslationPlan.Model.used(.service(.gemini))

    @Test func theModelIsNamedOnceItHasImprovedEverything() {
        #expect(TranslationStatus.ended(TranslationOutcome(isRefined: true), used) == .done(.service(.gemini)))
        #expect(TranslationStatus.ended(TranslationOutcome(), used) == .done(nil))
        #expect(TranslationStatus.ended(TranslationOutcome(), .unwanted) == .done(nil))
        // The languages of this Mac do not matter if the model has done it without them.
        let alone = TranslationOutcome(isRefined: true, problem: .missingLanguages(source: "en", target: "ja"))
        #expect(TranslationStatus.ended(alone, used) == .done(.service(.gemini)))
    }

    @Test func whatIsInTheWayComesInOrder() {
        let everything = TranslationOutcome(problem: .noText, modelProblem: .badKey, secrets: 3)
        #expect(TranslationStatus.ended(everything, used) == .notice(.noText))
        let secrets = TranslationOutcome(problem: .failed, modelProblem: .badKey, secrets: 3)
        #expect(TranslationStatus.ended(secrets, used) == .notice(.secrets(3)))
        let both = TranslationOutcome(problem: .failed, modelProblem: .badKey)
        #expect(TranslationStatus.ended(both, used) == .notice(.model(.badKey, .service(.gemini))))
        #expect(TranslationStatus.ended(both, .excluded) == .notice(.failed))
        let languages = TranslationOutcome(problem: .unsupported(source: "vi", target: "zh-Hant"))
        #expect(TranslationStatus.ended(languages, .unwanted) == .notice(.unsupported(source: "vi", target: "zh-Hant")))
        #expect(TranslationStatus.ended(TranslationOutcome(), .excluded) == .notice(.excluded))
        #expect(TranslationStatus.ended(TranslationOutcome(), .incomplete(.service(.gemini))) == .notice(.incomplete(.service(.gemini))))
    }

    private var problems: [ModelProblem] {
        [
            .badAddress, .noKey, .badKey, .noCredit, .tooManyRequests(seconds: nil), .unknownModel, .overloaded, .tooLarge, .refused, .noAnswer,
            .unreachable, .other(status: 500), .missing, .signedOut, .tooOld, .strange,
        ]
    }

    /// Tests run without the texts of the app, so all of these are the keys.
    @Test func everythingHasAText() throws {
        let folder = URL(filePath: #filePath).appending(path: "../../../../spec/strings").standardizedFileURL
        var keys: Set<String> = []
        for file in try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil) where file.pathExtension == "json" {
            keys.formUnion(try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any]).keys)
        }
        var notices: [TranslationNotice] = [
            .noText, .nothingToDo, .failed, .missingLanguages(source: "ja", target: "en"), .unsupported(source: "ja", target: "en"), .secrets(2),
            .incomplete(.service(.custom)), .excluded, .unwritten,
        ]
        for source in [ModelSource.service(.openAI), .service(.ollama), .service(.custom), .assistant(.dsh)] { notices += problems.map { .model($0, source) } }
        for notice in notices {
            let texts = [notice.text, notice.detail] + notice.actions.map(\.name)
            #expect(keys.isSuperset(of: texts), "\(notice)")
            #expect(NSImage(systemSymbolName: notice.symbol, accessibilityDescription: nil) != nil, "\(notice)")
        }
        let states: [TranslationStatus] = [
            .reading, .preparing, .translating, .refining(.service(.openAI)), .waiting(.service(.openAI), seconds: 5), .done(nil), .done(.service(.custom)),
        ]
        for state in states {
            #expect(keys.isSuperset(of: [state.text, state.detail].compactMap { $0 }), "\(state)")
            #expect(state.isBusy == (state.symbol == nil) && state.actions.isEmpty, "\(state)")
        }
    }

    @Test func thereIsAlwaysSomethingToDoAboutWhatCanBeRepaired() {
        for problem in problems where problem != .tooLarge && problem != .refused {
            #expect(!TranslationNotice.model(problem, .service(.openAI)).actions.isEmpty, "\(problem)")
        }
        #expect(TranslationNotice.secrets(1).actions == [.cover, .stay])
        #expect(TranslationNotice.missingLanguages(source: "ja", target: "en").actions == [.download])
    }

    @Test func onlyAWordInsteadOfANameLosesItsSpaces() {
        #expect(ModelSource.service(.openAI).joined("用 OpenAI 翻譯") == "用 OpenAI 翻譯")
        #expect(ModelSource.joined("用 模型 翻譯", around: "模型") == "用模型翻譯")
        #expect(ModelSource.joined("模型 正在忙", around: "模型") == "模型正在忙")
        #expect(ModelSource.joined("Improved with your model", around: "your model") == "Improved with your model")
    }
}

@Suite struct TranslatedTextTests {
    private func block(_ id: Int, _ area: CGRect, _ kind: TextBlock.Kind = .paragraph) -> (block: PageBlock, words: String) {
        (TranslationSample.block(id, kind, "", area), "\(id)")
    }

    @Test func anEmptyLineStandsWhereTheOriginalHadAir() {
        let blocks = [
            block(1, CGRect(x: 0, y: 0, width: 200, height: 20)), block(2, CGRect(x: 0, y: 26, width: 200, height: 20)),
            block(3, CGRect(x: 0, y: 80, width: 200, height: 20)),
        ]
        #expect(TranslatedText.joined(blocks) == "1\n2\n\n3")
        #expect(TranslatedText.joined([]).isEmpty)
    }

    @Test func anotherColumnIsAnotherText() {
        let blocks = [block(1, CGRect(x: 0, y: 200, width: 100, height: 20)), block(2, CGRect(x: 150, y: 0, width: 100, height: 20))]
        #expect(TranslatedText.joined(blocks) == "1\n\n2")
    }

    @Test func tablesAreMadeForSpreadsheets() {
        let blocks = (0..<6).map { index in
            block(index, CGRect(x: CGFloat(index % 3) * 100, y: CGFloat(index / 3) * 26, width: 60, height: 20), .cell)
        }
        #expect(TranslatedText.joined(blocks) == "0\t1\t2\n3\t4\t5")
    }

    @Test func nothingIsLeftOutWithoutAReason() {
        var blocks = [block(1, CGRect(x: 0, y: 0, width: 200, height: 20)), block(2, CGRect(x: 0, y: 26, width: 200, height: 20))]
        blocks[0].words = " \n"
        #expect(TranslatedText.joined(blocks) == "2")
    }
}

@Suite struct TranslatedPictureTests {
    private func patch(_ x: CGFloat, _ y: CGFloat) -> TranslatedPicture.Patch {
        TranslatedPicture.Patch(
            atlas: TranslationSample.atlas(), place: CGRect(x: 30, y: 10, width: 20, height: 12), area: CGRect(x: x, y: y, width: 20, height: 12))
    }

    @Test func onlyThePatchesChange() async throws {
        let content = TranslationSample.content(), result = try await TranslatedPicture.make(content, [patch(50, 40)])
        #expect(result.scale == content.scale && result.origin == content.origin && result.region.width == 200 && result.region.height == 100)
        // The right half of the patch is transparent.
        for (x, y, isGreen) in [(50, 40, true), (59, 51, true), (60, 45, false), (49, 40, false), (50, 39, false), (50, 52, false)] {
            #expect(result.picture.color(x: x, y: y)! == (isGreen ? 0 : 255, 255, isGreen ? 0 : 255), "\(x), \(y)")
        }
        // The one on the screen stays as it is.
        #expect(content.picture.color(x: 55, y: 45)! == (255, 255, 255))
    }

    /// The part of a display that was captured is still in the picture of all of it.
    @Test func onlyTheRegionIsLeft() async throws {
        var content = TranslationSample.content()
        content.region = PixelRect(x: 100, y: 20, width: 80, height: 60)
        let result = try await TranslatedPicture.make(content, [patch(0, 0)]).picture
        #expect(result.width == 80 && result.height == 60)
        #expect(result.color(x: 0, y: 0)! == (0, 255, 0) && result.color(x: 15, y: 5)! == (255, 255, 255))
        let untouched = try await TranslatedPicture.make(content, []).picture
        #expect(untouched.width == 80 && untouched.color(x: 0, y: 0)! == (255, 255, 255))
    }
}

@Suite struct LanguageMenuTests {
    private let store = TemporaryPreferences()

    @Test func whatWasChosenLastIsOnTop() {
        store.preferences[Key.translateTarget] = "zh-Hant"
        for tag in ["ja", "ko", "xx-nothing", "fr", "de", "ja", "es"] { LanguageMenu.remember(tag, store.preferences) }
        let recent = LanguageMenu.recent(store.preferences)
        #expect(recent.first == "es" && recent.count == 4 && Set(recent).count == 4 && !recent.contains("xx-nothing"))
        #expect(recent.contains("ja") && !recent.contains("ko"))
    }

    @Test func theLanguagesOfTheSettingsAreThereFromTheBeginning() throws {
        store.preferences[Key.translateTarget] = "zh-Hant"
        store.preferences[Key.translateSecond] = "ja"
        #expect(LanguageMenu.recent(store.preferences) == ["zh-Hant", "ja"])
        var chosen: [String] = []
        let items = LanguageMenu.items(current: "ja", store.preferences) { chosen.append($0) }
        #expect(items.filter { $0.state == .on }.map(\.title) == [TranslationLanguages.name(of: "ja")])
        #expect(items.filter(\.isSeparatorItem).count == 1 && items.count == translationLanguages().count + 1)
        #expect(Set(items.map(\.title)).count == items.count)
        NSApplication.shared.sendAction(try #require(items[0].action), to: items[0].target, from: items[0])
        #expect(chosen == ["zh-Hant"])
    }
}

@Suite struct AppDirectoryTests {
    private let folder = TemporaryFolder()

    @Test func appsAreFoundByTheirName() async throws {
        let contents = folder.url.appending(path: "Nobody Has This App.app/Contents")
        try FileManager.default.createDirectory(at: contents, withIntermediateDirectories: true)
        let information = ["CFBundleIdentifier": "com.example.nobody", "CFBundlePackageType": "APPL"]
        try PropertyListSerialization.data(fromPropertyList: information, format: .xml, options: 0).write(to: contents.appending(path: "Info.plist"))
        let folders = [folder.url.path]
        #expect(await AppDirectory.identifier(named: "Nobody Has This App", in: folders) == "com.example.nobody")
        #expect(await AppDirectory.identifier(named: "Nobody Has That App", in: folders) == nil)
        #expect(await AppDirectory.identifier(named: "", in: folders) == nil)
        #expect(await AppDirectory.identifier(named: nil, in: folders) == nil)
    }
}
