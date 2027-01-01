import Export
import Foundation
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
        #expect(try StoredCapture.marks(of: stored, in: history.store).frame()?.flipped == true)
    }

    /// They may cover something, and without them everybody would see it.
    @Test(arguments: ["{", nil]) func doesNotOpenWithoutItsMarks(damaged: String?) async throws {
        let entry = try history.add(marks: croppedAndCovered())
        #expect(try await model(entry).phase == .ready)
        let file = history.store.image(of: entry.id).deletingLastPathComponent().appending(path: "marks.json")
        try FileManager.default.removeItem(at: file)
        try damaged.map { try Data($0.utf8).write(to: file) }
        #expect(try await model(entry).phase == .failed)
        #expect(throws: ExportError.unreadable) { try StoredCapture(entry, in: history.store) }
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
