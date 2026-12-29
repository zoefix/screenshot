import CoreGraphics
import Foundation
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct SaveFolderTests {
    private let folder = FileManager.default.temporaryDirectory.appending(
        path: "screenshot-studio-" + UUID().uuidString, directoryHint: .isDirectory)

    @Test func theDefaultIsNeverMissing() {
        let standard = SaveFolder(path: "")
        #expect(standard.isDefault && !standard.isMissing)
        #expect(standard.url == AppPaths.defaultSaveFolder)
        #expect(standard.displayPath.hasPrefix("~/"))
    }

    @Test func understandsTheHomeFolder() {
        #expect(SaveFolder(path: "~/Shots").url.path == NSHomeDirectory() + "/Shots")
        #expect(SaveFolder(path: NSHomeDirectory() + "/Shots").displayPath == "~/Shots")
    }

    @Test func noticesAFolderThatIsGone() throws {
        let chosen = SaveFolder(path: folder.path)
        #expect(chosen.isMissing)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(!chosen.isMissing)
    }

    @Test func acceptsOnlyFoldersThatCanBeWrittenTo() throws {
        let manager = FileManager.default
        try manager.createDirectory(at: folder, withIntermediateDirectories: true)
        defer {
            try? manager.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path)
            try? manager.removeItem(at: folder)
        }
        #expect(SaveFolder.path(for: folder) == folder.standardizedFileURL.path)
        let file = folder.appending(path: "file")
        try Data().write(to: file)
        #expect(SaveFolder.path(for: file) == nil)
        #expect(SaveFolder.path(for: folder.appending(path: "nowhere")) == nil)
        try manager.setAttributes([.posixPermissions: 0o500], ofItemAtPath: folder.path)
        #expect(SaveFolder.path(for: folder) == nil)
    }
}

@Suite struct FileNameTemplateTests {
    private let standard = "Screenshot {date} {time}"

    @Test func theDefaultIsStoredAsNothing() {
        #expect(FileNameTemplate.stored(for: standard, standard: standard).isEmpty)
        #expect(FileNameTemplate.stored(for: "  \(standard) ", standard: standard).isEmpty)
        #expect(FileNameTemplate.stored(for: " ", standard: standard).isEmpty)
        #expect(FileNameTemplate.shown(for: "", standard: standard) == standard)
    }

    @Test func keepsWhatTheUserTyped() {
        #expect(FileNameTemplate.stored(for: "{app} {date} ", standard: standard) == "{app} {date}")
        #expect(FileNameTemplate.shown(for: "{app}", standard: standard) == "{app}")
        #expect(FileNameTemplate.stored(for: String(repeating: "a", count: 900), standard: standard).count == 200)
    }

    @Test func theExampleLooksLikeARealFile() throws {
        let moment = DateComponents(year: 2026, month: 12, day: 9, hour: 7, minute: 5, second: 3)
        let date = try #require(Calendar.current.date(from: moment))
        #expect(FileNameTemplate.example(standard, at: date, format: .jpeg) == "Screenshot 2026-12-09 07.05.03.jpg")
    }

    @Test func offersEveryPartInBraces() {
        #expect(FileNameToken.allCases.map(\.text) == ["{date}", "{time}", "{app}", "{width}", "{height}"])
    }
}

@Suite struct BackdropColorTests {
    @Test(arguments: ["#000000", "#FFFFFF", "#E8ECF4", "#0A7BC3"]) func survivesTheColorPanel(hex: String) throws {
        let color = try #require(RGB(hex: hex))
        #expect(RGB(color.cgColor) == color)
    }

    @Test func convertsOtherColorSpaces() throws {
        #expect(RGB(CGColor(gray: 1, alpha: 1)) == RGB(red: 255, green: 255, blue: 255))
        let wide = try #require(CGColorSpace(name: CGColorSpace.displayP3))
        let vivid = try #require(CGColor(colorSpace: wide, components: [1, 0, 0, 1]))
        #expect(RGB(vivid)?.red == 255)
    }
}
