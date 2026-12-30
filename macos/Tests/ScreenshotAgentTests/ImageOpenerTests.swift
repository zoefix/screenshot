import Export
import Foundation
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@Suite struct ImageOpenerTests {
    private let settings = TemporaryPreferences()
    private let folder = TemporaryFolder()
    private var preferences: Preferences { settings.preferences }
    private var backdrops: BackdropPictures { BackdropPictures(folder: folder.url) }

    private func opener(_ makeBackdrop: @escaping @Sendable (Data) async throws -> Data) -> ImageOpener {
        let store = CaptureStore(root: folder.url.appending(path: "Captures"))
        return ImageOpener(
            preferences: preferences, history: HistoryKeeper(preferences: preferences, store: store, reader: NoReader()), backdrops: backdrops,
            makeBackdrop: makeBackdrop)
    }

    /// As Studio leaves it for this app.
    private func copy(_ id: String) throws -> URL {
        let file = folder.url.appending(path: id)
        try Data([1, 2, 3]).write(to: file)
        return file
    }

    @Test func aPictureOfTheUserIsTheBackdropFromNowOn() async throws {
        let id = UUID().uuidString, file = try copy(id)
        try await opener { Data($0.reversed()) }.takeBackdrop(file, as: id)
        #expect(preferences[Key.backdropPicture] == id && preferences[Key.backdrop] == .picture)
        let kept = try #require(backdrops.file(id))
        #expect(try Data(contentsOf: kept) == Data([3, 2, 1]))
        #expect(!FileManager.default.fileExists(atPath: file.path), "the copy has done its work")
    }

    @Test func whatIsNoImageChangesNothing() async throws {
        let id = UUID().uuidString, file = try copy(id)
        await #expect(throws: ExportError.unreadable) {
            try await opener { _ in throw ExportError.unreadable }.takeBackdrop(file, as: id)
        }
        #expect(preferences[Key.backdropPicture].isEmpty && preferences[Key.backdrop] == .dawn && backdrops.file(id) == nil)
        #expect(!FileManager.default.fileExists(atPath: file.path))
    }

    @Test func nothingIsLargerThanItHasToBe() throws {
        let long = try ImageOpener.fitted(solidPicture(6000, 12, 0xFF00_FF00)), small = solidPicture(40, 30, 0xFF00_FF00)
        #expect(long.width == BackdropPictures.longestSide && long.height == 10)
        #expect(try ImageOpener.fitted(small) === small)
    }
}

private nonisolated struct NoReader: TextReading {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult { ReadResult() }
}
