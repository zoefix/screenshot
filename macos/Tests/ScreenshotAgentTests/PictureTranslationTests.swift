import CoreGraphics
import Export
import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import ScreenshotAgent

@Suite struct PictureTranslationTests {
    private let store = TemporaryPreferences()
    private let model = TranslationPlan.Model.used(.service(.openAI))

    private func translation(
        _ client: FakeTranslator, _ model: TranslationPlan.Model = .unwanted, apps: [String] = [], access: (@Sendable () -> ModelAccess)? = nil,
        target: @escaping @Sendable () -> String = { "zh-Hant" }
    ) -> PictureTranslation {
        let planner = FakePlanner(model: model, access: access, target: target)
        return PictureTranslation(TranslationSample.content(), apps: apps, preferences: store.preferences, planner: planner, client: client)
    }

    /// Starts, and waits until everything is done.
    private func finished(_ translation: PictureTranslation) async -> Bool {
        translation.start()
        return await eventually { !translation.status.isBusy }
    }

    private func texts(_ translation: PictureTranslation) -> [Int: String] { translation.words.mapValues { $0.block.text } }

    // MARK: This Mac alone

    @Test func theWordsComeAfterTheirPlaces() async throws {
        let translation = translation(FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return TranslationOutcome()
        })
        var pages = 0, changes: [[Int]] = [], seen: [TranslationStatus] = []
        translation.onPage = { pages += 1 }
        translation.onWords = { changes.append($0) }
        translation.onStatus = { seen.append(translation.status) }
        #expect(await finished(translation))
        #expect(pages == 1 && changes == [[0, 1]] && seen == [.translating, .done(nil)])
        #expect(texts(translation) == [0: "你好", 1: "世界"] && translation.edition == 1)
        #expect(translation.text == "你好\n世界\n42" && translation.idleModel == nil)
    }

    @Test func whoeverIsGoneIsNoAnswer() async {
        let translation = translation(FakeTranslator { _, _, _ in throw ReadingError.service("gone") })
        #expect(await finished(translation))
        #expect(translation.status == .notice(.failed) && translation.words.isEmpty && translation.text.isEmpty)
        translation.close()
    }

    @Test func rubbishDoesNoHarm() async throws {
        let translation = translation(FakeTranslator { _, _, tell in
            var page = TranslationSample.page(), wide = page.blocks[0], unreal = page.blocks[1]
            wide.id = 7
            wide.area.size.width = 5000
            unreal.id = 8
            unreal.area.origin.x = .nan
            page.blocks[1].lines.append(CGRect(x: -900, y: 0, width: 10, height: 10))
            page.blocks += [wide, unreal, page.blocks[0]]
            tell(.page(page))
            var outside = TranslationSample.lettered(0, "a", .system), stretched = outside, foreign = outside
            outside.place.origin.x = 90
            stretched.area.size.width = 20
            foreign.id = 99
            tell(.lettered(TranslationSample.atlas(), [outside, stretched, foreign]))
            return TranslationOutcome()
        })
        #expect(await finished(translation))
        let page = try #require(translation.page)
        #expect(page.blocks.map(\.id) == [0, 1, 2] && page.blocks[1].lines.count == 1)
        #expect(translation.words.isEmpty)
    }

    // MARK: With a model

    @Test func aModelOnlyChangesWhatItKnowsBetter() async {
        let translation = translation(FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            tell(.refining)
            tell(.lettered(TranslationSample.atlas(), [TranslationSample.lettered(1, "全世界", .model)]))
            return TranslationOutcome(isRefined: true)
        }, model)
        var changes: [[Int]] = [], seen: [TranslationStatus] = []
        translation.onWords = { changes.append($0) }
        translation.onStatus = { seen.append(translation.status) }
        #expect(await finished(translation))
        #expect(changes == [[0, 1], [1]] && seen == [.translating, .refining(.service(.openAI)), .done(.service(.openAI))])
        #expect(texts(translation) == [0: "你好", 1: "全世界"] && translation.idleModel == nil)
    }

    /// Asked for everything once more, this Mac must not take the place of a better translation until the model has answered.
    @Test func betterWordsStayUntilThereAreOthers() async {
        let translation = translation(FakeTranslator { _, round, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words("哈囉", "世界"))
            guard round == 1 else { return TranslationOutcome(modelProblem: .unreachable) }
            tell(TranslationSample.words("您好", "全世界", .model))
            return TranslationOutcome(isRefined: true)
        }, model)
        #expect(await finished(translation))
        #expect(texts(translation) == [0: "您好", 1: "全世界"])
        var changes: [[Int]] = []
        translation.onWords = { changes.append($0) }
        #expect(await finished(translation))
        #expect(changes == [[0, 1]] && texts(translation) == [0: "哈囉", 1: "世界"])
        #expect(translation.status == .notice(.model(.unreachable, .service(.openAI))) && translation.idleModel == .service(.openAI))
    }

    @Test func cardNumbersWaitForTheUser() async throws {
        let client = FakeTranslator { job, _, tell in
            tell(.page(TranslationSample.page()))
            if !job.onlyModel { tell(TranslationSample.words()) }
            guard job.model != nil else { return TranslationOutcome() }
            return job.secrets == .cover ? TranslationOutcome(isRefined: true) : TranslationOutcome(secrets: 2)
        }
        let covered = translation(client, model)
        #expect(await finished(covered))
        #expect(covered.status == .notice(.secrets(2)))
        covered.cover()
        #expect(covered.status == .refining(.service(.openAI)))
        #expect(await eventually { covered.status == .done(.service(.openAI)) })
        let job = try #require(client.jobs.last)
        #expect(job.onlyModel && job.secrets == .cover && job.page == TranslationSample.page())

        let kept = translation(client, model)
        #expect(await finished(kept))
        kept.stay()
        #expect(kept.status == .done(nil) && kept.idleModel == .service(.openAI))
        // This also counts for everything else that happens to the picture.
        #expect(await finished(kept))
        #expect(client.jobs.last?.model == nil && kept.status == .done(nil))
        kept.refineAfterAll()
        #expect(await eventually { kept.status == .notice(.secrets(2)) })
    }

    @Test func aModelThatIsTiredIsAskedAgain() async {
        let translation = translation(FakeTranslator { job, round, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return round == 1 ? TranslationOutcome(modelProblem: .tooManyRequests(seconds: 1)) : TranslationOutcome(isRefined: job.onlyModel)
        }, model)
        var seen: [TranslationStatus] = []
        translation.onStatus = { seen.append(translation.status) }
        #expect(await finished(translation))
        #expect(seen == [.translating, .waiting(.service(.openAI), seconds: 1), .refining(.service(.openAI)), .done(.service(.openAI))])
    }

    /// The first part has been paid for already.
    @Test func whatIsThereIsNotAskedForAgain() async {
        let client = FakeTranslator { _, round, tell in
            tell(.page(TranslationSample.page()))
            guard round == 1 else { return TranslationOutcome(isRefined: true) }
            tell(.lettered(TranslationSample.atlas(), [TranslationSample.lettered(0, "您好", .model), TranslationSample.lettered(1, "世界", .system)]))
            return TranslationOutcome(modelProblem: .tooManyRequests(seconds: 1))
        }
        let translation = translation(client, model)
        #expect(await finished(translation))
        #expect(client.jobs.map(\.finished) == [[], [0]] && client.jobs[1].onlyModel)
        // Whoever asks for it gets everything once more, but for what they have written themselves.
        translation.write("世界！", into: 1)
        #expect(await eventually { texts(translation)[1] == "世界！" })
        translation.refineAfterAll()
        #expect(await eventually { client.jobs.count == 3 && !translation.status.isBusy })
        #expect(client.jobs[2].finished == [1])
    }

    /// Words that are cut off are not in the picture, and neither are those that the user does not want to see.
    @Test func theModelIsToldWhatIsCompleteAlready() async {
        let client = FakeTranslator { job, _, tell in
            tell(.page(TranslationSample.page()))
            let words = [TranslationSample.lettered(0, "你好", .system), TranslationSample.lettered(1, "世界", .system, isTruncated: true)]
            if !job.onlyModel { tell(.lettered(TranslationSample.atlas(), words)) }
            return TranslationOutcome(modelProblem: .unreachable)
        }
        let translation = translation(client, model)
        #expect(await finished(translation))
        translation.refineAfterAll()
        #expect(await eventually { client.jobs.count == 2 && !translation.status.isBusy })
        translation.restore(0, true)
        translation.refineAfterAll()
        #expect(await eventually { client.jobs.count == 3 && !translation.status.isBusy })
        #expect(client.jobs.map(\.onlyModel) == [false, true, true])
        #expect(client.jobs.map(\.lettered) == [[], [0], []])
    }

    /// The user goes to the settings while a translation is under way.
    @Test func onlyTheModelThatHasRefusedSomethingIsRemembered() async {
        let preferences = store.preferences
        func refused(_ outcome: TranslationOutcome, meanwhile change: @escaping @Sendable () -> Void) async -> [ModelWish] {
            preferences[Key.model(of: .openAI)] = ModelChoice(id: "one")
            preferences[Key.modelTemperature(of: .openAI)] = 1.8
            let translation = translation(FakeTranslator { _, _, tell in
                tell(.page(TranslationSample.page()))
                change()
                return outcome
            }, model) { ModelAccess(.openAI, preferences) }
            #expect(await finished(translation))
            return preferences[Key.model(of: .openAI)].traits.without
        }
        let done = TranslationOutcome(isRefined: true, refused: [.temperature])
        #expect(await refused(done) {} == [.temperature])
        #expect(await refused(done) { preferences[Key.model(of: .openAI)] = ModelChoice(id: "other") } == [])
        #expect(await refused(done) { preferences[Key.modelTemperature(of: .openAI)] = 0.3 } == [])
        // When it has not helped to leave it out, it may have been something else.
        #expect(await refused(TranslationOutcome(modelProblem: .other(status: 400), refused: [.temperature])) {} == [])
    }

    @Test func nobodyWaitsForALongTime() async {
        let problem = ModelProblem.tooManyRequests(seconds: 900)
        let translation = translation(FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            return TranslationOutcome(modelProblem: problem)
        }, model)
        #expect(await finished(translation))
        #expect(translation.status == .notice(.model(problem, .service(.openAI))))
    }

    @Test func oneSecretAppIsEnough() async {
        let client = FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            return TranslationOutcome()
        }
        let translation = translation(client, model, apps: ["com.example.notes", FakePlanner.secretApp])
        #expect(await finished(translation))
        #expect(client.jobs.map(\.model) == [nil] && translation.status == .notice(.excluded))
    }

    // MARK: Changes of the user

    @Test func whatTheUserWritesStays() async throws {
        let client = FakeTranslator { job, _, tell in
            tell(.page(TranslationSample.page(job.target)))
            tell(TranslationSample.words("\(job.target) 1", "\(job.target) 2"))
            return TranslationOutcome()
        }
        let translation = translation(client)
        #expect(await finished(translation))
        translation.write("  哈囉  ", into: 0)
        #expect(await eventually { texts(translation)[0] == "哈囉" })
        #expect(translation.words[0]?.block.origin == .user && translation.edition == 2)
        #expect(await finished(translation))
        #expect(texts(translation) == [0: "哈囉", 1: "zh-Hant 2"])
        // In another language it means nothing any more.
        translation.translate(into: "ja")
        #expect(translation.target == "ja" && texts(translation)[0] == "哈囉")
        #expect(await eventually { !translation.status.isBusy })
        #expect(texts(translation) == [0: "ja 1", 1: "ja 2"])
        let job = try #require(client.jobs.last)
        #expect(job.target == "ja" && job.second == "ja" && job.page != nil && store.preferences[Key.translateTarget] == "ja")
        #expect(LanguageMenu.recent(store.preferences).first == "ja")
    }

    @Test func wordsInTheOldLanguageDoNotStay() async {
        let translation = translation(FakeTranslator { job, _, tell in
            tell(.page(TranslationSample.page(job.target)))
            guard job.target == "zh-Hant" else { return TranslationOutcome(problem: .missingLanguages(source: "en", target: job.target)) }
            tell(TranslationSample.words())
            return TranslationOutcome()
        })
        #expect(await finished(translation))
        translation.translate(into: "ja")
        #expect(translation.words.count == 2)
        #expect(await eventually { !translation.status.isBusy })
        #expect(translation.words.isEmpty && translation.status == .notice(.missingLanguages(source: "en", target: "ja")))
    }

    /// The words are still on their way into the picture when the user chooses another language.
    @Test func whatComesTooLateForItsLanguageIsLeftOut() async {
        let client = FakeTranslator(letter: { _ in
            // A reader that has begun does not stop at once.
            try? await Task.sleep(for: .milliseconds(100))
            return (TranslationSample.atlas(), [TranslationSample.lettered(0, "哈囉", .system)])
        }) { job, _, tell in
            tell(.page(TranslationSample.page(job.target)))
            tell(TranslationSample.words("\(job.target) 1", "\(job.target) 2"))
            return TranslationOutcome()
        }
        let translation = translation(client)
        #expect(await finished(translation))
        translation.write("哈囉", into: 0)
        var changes: [[Int]] = []
        translation.onWords = { changes.append($0) }
        translation.translate(into: "ja")
        #expect(changes == [[0]], "whoever waits for the words learns that there are none")
        #expect(await eventually { !translation.status.isBusy })
        try? await Task.sleep(for: .milliseconds(300))
        #expect(texts(translation) == [0: "ja 1", 1: "ja 2"])
    }

    /// Nobody tells when the user chooses another language in the settings. The next job finds out.
    @Test func theLanguageOfTheSettingsCountsAsWell() async {
        let target = Mutex("zh-Hant")
        let client = FakeTranslator { job, _, tell in
            tell(.page(TranslationSample.page(job.target)))
            guard job.target == "zh-Hant" else { return TranslationOutcome(problem: .missingLanguages(source: "en", target: job.target)) }
            tell(TranslationSample.words())
            return TranslationOutcome()
        }
        let translation = translation(client, target: { target.withLock { $0 } })
        #expect(await finished(translation))
        translation.write("哈囉", into: 0)
        #expect(await eventually { texts(translation)[0] == "哈囉" })
        // In the same one, the words of the user stay.
        #expect(await finished(translation))
        target.withLock { $0 = "ja" }
        #expect(await finished(translation))
        #expect(client.jobs.map(\.finished) == [[], [0], []])
        #expect(translation.words.isEmpty && translation.status == .notice(.missingLanguages(source: "en", target: "ja")))
    }

    @Test func aBlockGoesBackToItsOriginal() async throws {
        let translation = translation(FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return TranslationOutcome()
        })
        #expect(await finished(translation))
        var changes: [[Int]] = []
        translation.onWords = { changes.append($0) }
        translation.restore(1, true)
        translation.restore(1, true)
        #expect(changes == [[1]] && translation.text == "你好\nThe world\n42")
        let picture = try await translation.composer()().picture
        #expect(picture.color(x: 15, y: 15)! == (0, 255, 0) && picture.color(x: 15, y: 45)! == (255, 255, 255))
        translation.restore(1, false)
        #expect(translation.text == "你好\n世界\n42")
        // Without any words, the original is what is left.
        translation.write(" \n ", into: 0)
        #expect(translation.restored == [0] && translation.text == "Hello\n世界\n42")
    }

    @Test func wordsThatCannotBeWrittenAreReported() async {
        let translation = translation(FakeTranslator(letter: { _ in throw ReadingError.service("no room") }) { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return TranslationOutcome()
        })
        #expect(await finished(translation))
        translation.write("哈囉", into: 0)
        #expect(await eventually { translation.status == .notice(.unwritten) })
        #expect(texts(translation)[0] == "你好")
        translation.write("", into: 0)
        #expect(translation.status == .done(nil))
    }

    @Test func theGlossaryCountsAtOnce() async throws {
        let client = FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            return TranslationOutcome(problem: .nothingToDo)
        }
        let translation = translation(client)
        #expect(await finished(translation))
        #expect(translation.learn(Glossary.Entry(word: " Aurora ", translation: "")))
        #expect(await eventually { client.jobs.count == 2 && !translation.status.isBusy })
        #expect(store.preferences[Key.glossary].entries == [Glossary.Entry(word: "Aurora")] && client.jobs[1].page != nil)
        #expect(!translation.learn(Glossary.Entry(word: " ")))
    }

    // MARK: Ending

    @Test func closingStopsTheWork() async {
        let isStopped = Mutex(false)
        let translation = translation(FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            do { try await Task.sleep(for: .seconds(60)) } catch { isStopped.withLock { $0 = true } }
            return TranslationOutcome()
        })
        translation.start()
        #expect(await eventually { translation.words.count == 2 })
        var isTold = false
        translation.onWords = { _ in isTold = true }
        translation.close()
        #expect(translation.words.isEmpty && translation.page == nil)
        #expect(await eventually { isStopped.withLock { $0 } })
        #expect(!isTold)
    }
}
