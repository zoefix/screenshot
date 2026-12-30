import Foundation
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import StudioUI

/// Pictures behind images are chosen here, but only the resident app has them decoded.
@Suite struct PictureImportTests {
    private let history = TemporaryHistory()
    private let folder: URL

    init() throws {
        folder = history.store.root.appending(path: "Imports", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    private func image() throws -> URL {
        let file = history.store.root.appending(path: "picture.png")
        try solidPicture(20, 10, 0xFF00_FF00).read { try PixelCore.png($0) }.write(to: file)
        return file
    }

    /// What the resident app has been asked to make the picture behind images.
    private func identifier() -> String? {
        guard case .importBackdrop(let id) = history.outbox.commands.last else { return nil }
        return id
    }

    @Test func waitsUntilTheResidentAppIsDone() async throws {
        let intake = PictureImport(folder: folder, patience: .seconds(40)), image = try image()
        intake.take(image, for: history.studio)
        #expect(intake.isUnderway)
        #expect(await eventually { identifier() != nil })
        let id = try #require(identifier()), copy = folder.appending(path: id)
        #expect(try Data(contentsOf: copy) == Data(contentsOf: image) && intake.isUnderway)
        // That is what it does.
        history.preferences.store[Key.backdropPicture] = id
        try FileManager.default.removeItem(at: copy)
        #expect(await eventually { !intake.isUnderway })
        #expect(!intake.hasFailed && FileManager.default.fileExists(atPath: image.path))
    }

    @Test func givesUpWhenNobodyIsThere() async throws {
        let intake = PictureImport(folder: folder, patience: .milliseconds(50))
        intake.take(try image(), for: history.studio)
        #expect(await eventually { !intake.isUnderway })
        #expect(identifier() != nil && !intake.hasFailed)
    }

    @Test func handsOnNothingButImages() async throws {
        let text = history.store.root.appending(path: "notes.txt"), intake = PictureImport(folder: folder)
        try Data("Notes".utf8).write(to: text)
        intake.take(text, for: history.studio)
        #expect(await eventually { intake.hasFailed })
        #expect(!intake.isUnderway && history.outbox.commands.isEmpty)
    }

}
