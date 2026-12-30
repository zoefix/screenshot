import Foundation
import ScreenshotKit
import Testing
@testable import UpdaterKit

@Suite struct WorkspaceTests {
    private let folder: TemporaryFolder
    private let manager = FileManager.default

    init() throws { folder = try TemporaryFolder() }

    private func permissions(of url: URL) throws -> Int? {
        try manager.attributesOfItem(atPath: url.path)[.posixPermissions] as? Int
    }

    @Test func isPrivateAndGoesAwayWithEverythingInIt() throws {
        let app = try folder.makeApp(version: "1.0.0")
        let workspace = try Workspace.create(for: app)
        let access = try permissions(of: workspace.url)
        #expect(access == 0o700)
        try Data("zip".utf8).write(to: workspace.archive)
        try Data("program".utf8).write(to: workspace.updater)
        try Data("library".utf8).write(to: workspace.libraries[1])
        try manager.copyItem(at: app, to: workspace.candidate.app)
        try manager.copyItem(at: app, to: workspace.previousApp)
        workspace.remove()
        #expect(!manager.fileExists(atPath: workspace.url.path))
    }

    @Test func neverRemovesWhatItDidNotMake() throws {
        let mine = try folder.write(Data("mine".utf8), to: "home/letter.txt")
        Workspace(url: folder.url.appending(path: "home")).remove()
        #expect(manager.fileExists(atPath: mine.path))
    }

    @Test func recognizesOnlyAPrivateFolder() throws {
        let program = try folder.write(Data(), to: "work/screenshot-updater", permissions: 0o700)
        let place = program.deletingLastPathComponent()
        try manager.setAttributes([.posixPermissions: 0o755], ofItemAtPath: place.path)
        #expect(throws: UpdateError.self) { try Workspace.holding(program) }
        try manager.setAttributes([.posixPermissions: 0o700], ofItemAtPath: place.path)
        let workspace = try Workspace.holding(program)
        #expect(workspace.updater.path == program.path)
        #expect(throws: UpdateError.self) { try Workspace.holding(place.appending(path: "other")) }
        #expect(throws: UpdateError.self) { try Workspace.holding(nil) }
    }

    @Test func noticesWhenThereIsNoRoom() throws {
        let workspace = Workspace(url: folder.url)
        try workspace.requireSpace(for: 1)
        let error = #expect(throws: UpdateError.self) { try workspace.requireSpace(for: 1 << 60) }
        #expect(error?.failure == .diskSpace)
    }

    @Test func unpacksAnArchive() async throws {
        let app = try folder.makeApp(version: "2.0.0"), workspace = try Workspace.create(for: app)
        defer { workspace.remove() }
        let status = try await run(
            "/usr/bin/ditto", "-c", "-k", "--norsrc", "--noextattr", "--noacl", "--keepParent", app.path,
            workspace.archive.path)
        #expect(status == 0)
        try await Unpacker.unpack(in: workspace)
        let information = try BundleInfo(of: workspace.candidate.app)
        #expect(information.version == "2.0.0")
    }

    @Test func leavesNothingBehindWhenAnArchiveIsRefused() async throws {
        let workspace = try Workspace.create(for: folder.url)
        defer { workspace.remove() }
        try ZipBuilder("Screenshot.app/../evil").archive.write(to: workspace.archive)
        let error = await #expect(throws: UpdateError.self) { try await Unpacker.unpack(in: workspace) }
        #expect(error?.failure == .archive)
        let contents = try manager.contentsOfDirectory(atPath: workspace.unpacked.path)
        #expect(contents.isEmpty)
    }

    @Test func digestsFiles() throws {
        let file = try folder.write(Data("abc".utf8), to: "abc")
        let digest = try FileDigest.sha256(of: file)
        #expect(digest == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    }
}

@Suite struct UpdateErrorTests {
    @Test func recognizesAFullDiskAndMissingPermissions() {
        let full = NSError(domain: NSPOSIXErrorDomain, code: Int(ENOSPC))
        let wrapped = CocoaError(.fileWriteUnknown, userInfo: [NSUnderlyingErrorKey: full])
        #expect(UpdateError(.unknown, "Writing", wrapped).failure == .diskSpace)
        #expect(UpdateError(.unknown, "Writing", CocoaError(.fileWriteOutOfSpace)).failure == .diskSpace)
        #expect(UpdateError(.unknown, "Writing", CocoaError(.fileWriteNoPermission)).failure == .notWritable)
        #expect(UpdateError(.archive, "Reading", CocoaError(.fileReadCorruptFile)).failure == .archive)
    }

    @Test func keepsPathsOutOfTheLog() {
        let error = CocoaError(.fileNoSuchFile, userInfo: [NSFilePathErrorKey: "/Users/somebody/secret"])
        #expect(!UpdateError(.archive, "Reading", error).detail.contains("somebody"))
    }

    /// The window that shows a failure looks its text up by the name of the case.
    @Test func everyFailureHasAText() throws {
        let repository = URL(filePath: #filePath).appending(path: "../../../..").standardizedFileURL
        let file = try Data(contentsOf: repository.appending(path: "spec/strings/update.json"))
        let texts = try JSONDecoder().decode([String: [String: String]].self, from: file)
        for failure in UpdateFailure.allCases {
            #expect(texts["update.failed.\(failure.rawValue)"]?["en"]?.isEmpty == false)
        }
    }
}
