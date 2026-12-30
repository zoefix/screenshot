import Export
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// A picture that another program has asked for is translated on this Mac, and goes no further by itself.
@Suite struct HomePlannerTests {
    private let store = TemporaryPreferences()
    private let planner = HomePlanner(FakePlanner(model: .used(.service(.openAI))))

    @Test func onlyWhatBeginsInThereStaysHome() throws {
        let content = TranslationSample.content()
        var kept: TranslationPlan?
        planner.atHome { kept = planner.plan(for: content, app: nil) }
        let plan = try #require(kept), usual = planner.plan(for: content, app: nil)
        #expect(!plan.job.isRefined && usual.job.isRefined)
        // The user gets to know that there is a model.
        #expect(plan.model == usual.model && plan.job.target == usual.job.target)
    }

    @Test func theUserMayStillAskTheModel() async throws {
        let client = FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return TranslationOutcome()
        }
        let translation = PictureTranslation(
            TranslationSample.content(), apps: [], preferences: store.preferences, planner: planner, client: client)
        planner.atHome { translation.start() }
        #expect(await eventually { !translation.status.isBusy })
        #expect(translation.status == .done(nil) && translation.idleModel == .service(.openAI))
        let alone = try #require(client.jobs.first)
        #expect(!alone.isRefined && client.jobs.count == 1)

        translation.refineAfterAll()
        #expect(await eventually { !translation.status.isBusy })
        let asked = try #require(client.jobs.last)
        #expect(asked.model != nil && client.jobs.count == 2)
        translation.close()
    }
}
