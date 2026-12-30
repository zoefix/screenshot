import Foundation
import Testing
@testable import ScreenshotKit

@Suite struct BackdropPicturesTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: "backdrops-" + UUID().uuidString, directoryHint: .isDirectory)
    private var pictures: BackdropPictures { BackdropPictures(folder: folder) }

    init() throws { try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true) }

    @Test func keepsThemToThemselves() throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let id = UUID().uuidString
        #expect(pictures.file(id) == nil)
        try pictures.add(Data([1, 2, 3]), as: id)
        let file = try #require(pictures.file(id.lowercased()))
        #expect(try Data(contentsOf: file) == Data([1, 2, 3]) && file.pathExtension == "heic")
        let access = try FileManager.default.attributesOfItem(atPath: file.path)[.posixPermissions] as? NSNumber
        #expect(access?.intValue == 0o600)
        // Whoever comes later finds the new one.
        try pictures.add(Data([4]), as: id)
        #expect(try Data(contentsOf: file) == Data([4]))
    }

    @Test(arguments: ["", "../secret", "picture", "/etc/hosts"]) func nothingButAnIdentifierLeadsToAFile(id: String) {
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(pictures.file(id) == nil)
        #expect(throws: (any Error).self) { try pictures.add(Data([1]), as: id) }
    }

    @Test func forgetsThoseThatNobodyNeeds() throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let ids = (0..<3).map { _ in UUID().uuidString }
        for id in ids { try pictures.add(Data([1]), as: id) }
        // They have only just arrived.
        pictures.clean(keeping: [])
        #expect(ids.allSatisfy { pictures.file($0) != nil })
        pictures.clean(keeping: [ids[1], "nonsense", ""], olderThan: -5)
        #expect(ids.map { pictures.file($0) != nil } == [false, true, false])
    }
}
