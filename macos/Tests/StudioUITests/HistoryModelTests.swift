import AppKit
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct HistoryModelTests {
    private let history = TemporaryHistory()

    /// Four captures, the newest first: two of Safari, one of Notes, one of nothing in particular.
    private func filled() async throws -> (model: HistoryModel, ids: [String]) {
        let entries = try [
            history.add("Safari", daysAgo: 0.001), history.add("Notes", daysAgo: 1), history.add("Safari", daysAgo: 2),
            history.add(nil, kind: .selection, daysAgo: 3),
        ]
        let model = HistoryModel(history.studio)
        await model.take(.everything)
        return (model, entries.map(\.id))
    }

    @Test func showsTheNewestFirst() async throws {
        try history.add("Hidden", isTemporary: true)
        let (model, ids) = try await filled()
        #expect(model.shown.map(\.id) == ids && model.count == 4)
        #expect(model.days?.count == 4 && model.apps == ["Notes", "Safari"])
    }

    @Test func nothingIsKnownBeforeItIsRead() async {
        let model = HistoryModel(history.studio)
        #expect(model.days == nil)
        await model.take(.everything)
        #expect(model.days?.isEmpty == true && model.count == 0)
    }

    @Test func followsWhatOthersDo() async throws {
        let first = try history.add("Safari", daysAgo: 1), model = HistoryModel(history.studio)
        let following = Task { await model.follow() }
        defer { following.cancel() }
        #expect(await eventually { model.count == 1 })
        let second = try history.add("Notes")
        #expect(await eventually { model.shown.map(\.id) == [second.id, first.id] })
        let version = model.version(of: first.id)
        try history.store.addText("Hello", to: first.id)
        #expect(await eventually { model.shown.last?.text == "Hello" && model.version(of: first.id) > version })
        try history.store.remove([second.id])
        #expect(await eventually { model.shown.map(\.id) == [first.id] })
    }

    @Test func aSearchLeavesNothingSelectedThatCannotBeSeen() async throws {
        let (model, ids) = try await filled()
        model.select([ids[0], ids[1]])
        model.filter.query = "notes"
        #expect(await eventually { model.shown.map(\.id) == [ids[1]] })
        #expect(await eventually { model.selection == [ids[1]] })
        model.filter = HistoryFilter()
        #expect(await eventually { model.shown.count == 4 })
    }

    @Test func theFilterGoesWithTheLastCaptureOfItsApp() async throws {
        let (model, ids) = try await filled()
        model.filter.app = "Notes"
        #expect(await eventually { model.shown.map(\.id) == [ids[1]] })
        try history.store.remove([ids[1]])
        await model.take(.captures([ids[1]]))
        #expect(model.filter.app == nil && model.shown.map(\.id) == [ids[0], ids[2], ids[3]])
    }

    @Test func whatIsLeftTakesThePlaceOfWhatWasDeleted() async throws {
        let (model, ids) = try await filled()
        model.select([ids[1], ids[2]])
        model.delete(model.selected)
        #expect(await eventually { model.count == 2 })
        #expect(await eventually { model.selection == [ids[3]] })
        #expect(history.closed == [.editor(ids[1]), .editor(ids[2])])
        #expect(history.store.entry(ids[1]) == nil && history.store.entry(ids[0]) != nil)
        // After the last one comes the one before.
        model.delete(model.selected)
        #expect(await eventually { model.selection == [ids[0]] })
    }

    @Test func asksBeforeDeletingUnlessToldOtherwise() async throws {
        let (model, ids) = try await filled()
        model.select([ids[0]])
        model.perform(.delete)
        #expect(model.doomed?.map(\.id) == [ids[0]] && model.count == 4)
        model.doomed = nil
        history.studio.preferences[HistoryModel.asksBeforeDeleting] = false
        model.perform(.delete)
        #expect(model.doomed == nil)
        #expect(await eventually { model.count == 3 })
    }

    @Test func theLargePictureGoesFromOneToTheNext() async throws {
        let (model, ids) = try await filled()
        model.select([ids[1]])
        model.perform(.preview)
        #expect(model.viewer.entry?.id == ids[1])
        #expect(model.step(1) && model.viewer.entry?.id == ids[2] && model.selection == [ids[2]])
        #expect(model.step(-1) && model.step(-1) && model.viewer.entry?.id == ids[0])
        #expect(!model.step(-1) && model.viewer.entry?.id == ids[0])
        model.perform(.preview)
        #expect(model.viewer.entry == nil && model.selection == [ids[0]])
        #expect(!model.step(1))
    }

    @Test func severalSelectedOnesStayAmongThemselves() async throws {
        let (model, ids) = try await filled()
        model.select([ids[0], ids[2]])
        model.view()
        #expect(model.targets.map(\.id) == [ids[0]])
        #expect(model.step(1) && model.viewer.entry?.id == ids[2] && !model.step(1))
        #expect(model.selection == [ids[0], ids[2]])
    }

    @Test func theLargePictureGoesOnAfterDeleting() async throws {
        let (model, ids) = try await filled()
        model.select([ids[0]])
        model.view()
        model.delete(model.targets)
        #expect(await eventually { model.viewer.entry?.id == ids[1] })
        try history.store.removeAll()
        await model.take(.captures(Set(ids)))
        #expect(model.viewer.entry == nil && model.selection.isEmpty)
    }

    @Test func actionsKnowHowManyTheyTake() async throws {
        let (model, ids) = try await filled()
        #expect(HistoryAction.allCases.allSatisfy { !model.canPerform($0) })
        model.select([ids[0]])
        #expect(model.canPerform(.copy) && !model.canPerform(.stack))
        model.select(Set(ids))
        #expect(model.canPerform(.stack) && model.canPerform(.line) && model.canPerform(.save))
        model.view()
        #expect(!model.canPerform(.stack) && model.canPerform(.edit))
        model.perform(.edit)
        #expect(history.shown == [.editor(ids[0])])
    }

    @Test func theResidentAppTranslates() async throws {
        let (model, ids) = try await filled()
        model.select([ids[0], ids[1]])
        #expect(!model.canPerform(.translate))
        model.select([ids[1]])
        #expect(model.canPerform(.translate))
        model.perform(.translate)
        #expect(history.outbox.commands == [.translateCapture(ids[1])])
    }

    @Test func waitsForEverythingItWasAskedFor() async throws {
        let (model, ids) = try await filled()
        #expect(!model.isBusy)
        model.select([ids[0]])
        model.delete(model.selected)
        model.select([ids[1]])
        model.delete(model.selected)
        #expect(model.isBusy)
        await model.finish()
        #expect(!model.isBusy && model.count == 2 && history.store.entries().count == 2)
    }

    @Test func everyActionHasASymbol() {
        for action in HistoryAction.allCases {
            #expect(NSImage(systemSymbolName: action.symbol, accessibilityDescription: nil) != nil, "\(action)")
        }
    }

    @Test func onlyWindowsToWorkInNeedTheDock() {
        #expect(StudioWindows.isWorkplace(.history) && StudioWindows.isWorkplace(.editor(UUID().uuidString)))
        #expect(!StudioWindows.isWorkplace(.settings(.history)) && !StudioWindows.isWorkplace(.update))
    }

    @Test func thePictureIsAsLargeAsTheRoom() async throws {
        let entry = try history.add(width: 1200, height: 800, marks: MarkDocument.forPicture(width: 600, height: 400))
        let model = HistoryModel(history.studio)
        await model.take(.everything)
        model.select([entry.id])
        model.view()
        await model.viewer.load()
        #expect(model.viewer.picture == nil, "there is no room yet")
        model.viewer.room = CGSize(width: 300, height: 300)
        await model.viewer.load()
        let picture = try #require(model.viewer.picture)
        #expect(picture.image.width == 300 && picture.image.height == 200 && !model.viewer.hasFailed)
        #expect(picture.size == CGSize(width: 600, height: 400) && picture.pixels == CGSize(width: 1200, height: 800))
        model.endViewing()
        #expect(model.viewer.picture == nil)
    }

    @Test func aBrokenPictureIsNoSecret() async throws {
        let entry = CaptureEntry(kind: .window, appName: nil, width: 10, height: 10, scale: 1, style: .plain)
        try history.store.add(entry, image: Data([1, 2, 3]), marks: nil, preview: nil)
        let viewer = HistoryViewer(store: history.store, preferences: history.studio.preferences, reader: history.studio.reader)
        viewer.show(entry)
        viewer.room = CGSize(width: 100, height: 100)
        await viewer.load()
        #expect(viewer.hasFailed && viewer.picture == nil)
    }
}
