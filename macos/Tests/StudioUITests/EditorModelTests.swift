import Export
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct EditorModelTests {
    private let history = TemporaryHistory()

    private func model(_ entry: CaptureEntry) async throws -> EditorModel {
        let model = try #require(EditorModel(entry.id, store: history.store, preferences: history.preferences.store))
        await model.load()
        return model
    }

    /// The resident app translates what is in the history. It must not find an image in which something is not covered yet.
    @Test func nothingOlderComesLast() async throws {
        let entry = try history.add(), model = try await model(entry)
        #expect(await model.save())
        model.rotate()
        let first = Task { await model.save() }
        await Task.yield()
        model.flip()
        #expect(await model.save())
        _ = await first.value
        let stored = try #require(history.store.entry(entry.id))
        #expect(StoredCapture.marks(of: stored, in: history.store).frame()?.flipped == true)
    }

    @Test func saysWhenChangesCannotBeKept() async throws {
        let entry = try history.add(), model = try await model(entry)
        try history.store.remove([entry.id])
        #expect(await model.save(), "nothing has changed")
        model.rotate()
        let isKept = await model.save()
        #expect(!isKept)
    }
}
