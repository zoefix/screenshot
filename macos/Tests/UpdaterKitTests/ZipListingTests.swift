import Foundation
import Testing
@testable import UpdaterKit

@Suite struct ZipListingTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    private func read(_ builder: ZipBuilder) throws -> ZipListing { try ZipListing(builder.archive) }

    @Test func readsWhatDittoWrites() async throws {
        let app = try folder.makeApp(version: "2.0.0")
        try FileManager.default.createSymbolicLink(
            atPath: app.appending(path: "Contents/Resources/link").path, withDestinationPath: "texts.json")
        let archive = folder.url.appending(path: "app.zip")
        let status = try await run(
            "/usr/bin/ditto", "-c", "-k", "--norsrc", "--noextattr", "--noacl", "--keepParent", app.path, archive.path)
        #expect(status == 0)

        let listing = try ZipListing(contentsOf: archive)
        try listing.check(everythingIsIn: "Screenshot.app")
        #expect(listing.entries.filter(\.isLink).map(\.path) == ["Screenshot.app/Contents/Resources/link"])
        let texts = listing.entries.first { $0.path == "Screenshot.app/Contents/Resources/texts.json" }
        #expect(texts?.size == 2)
    }

    @Test func readsFilesFoldersAndLinks() throws {
        let entries = try read(ZipBuilder([
            .init(path: "A.app/", mode: 0o040_755), .init(path: "A.app/file", content: Data("text".utf8)),
            .link("A.app/link", to: "file"),
        ])).entries
        #expect(entries == [
            .init(path: "A.app/", size: 0, isLink: false), .init(path: "A.app/file", size: 4, isLink: false),
            .init(path: "A.app/link", size: 4, isLink: true),
        ])
    }

    @Test func refusesNamesThatDifferInFrontOfTheData() {
        let builder = ZipBuilder([.init(path: "A.app/file", pathInFront: "../../../file")])
        #expect(throws: UpdateError.self) { try read(builder) }
    }

    @Test func refusesFilesTheDirectoryDoesNotMention() {
        var builder = ZipBuilder("A.app/file")
        builder.stowaway = ZipBuilder("../evil").archive
        #expect(throws: UpdateError.self) { try read(builder) }
    }

    @Test func refusesCommentsAndDamage() {
        var commented = ZipBuilder("A.app/file")
        commented.comment = "hello"
        #expect(throws: UpdateError.self) { try read(commented) }

        let archive = ZipBuilder("A.app/file", "A.app/other").archive
        for length in 0..<archive.count {
            #expect(throws: UpdateError.self) { try ZipListing(archive.prefix(length)) }
        }
    }

    @Test(arguments: [
        "/A.app/file", "A.app/../file", "../A.app/file", "B.app/file", "A.app//file", "A.app/./file", "A.app/a\\b",
        "A.app/a\nb", "file", "a.app/file", "/", "",
    ])
    func refusesPathsOutsideTheApp(path: String) throws {
        let listing = try read(ZipBuilder("A.app/", path))
        #expect(throws: UpdateError.self) { try listing.check(everythingIsIn: "A.app") }
    }

    @Test func acceptsOrdinaryPaths() throws {
        try read(ZipBuilder("A.app/", "A.app/Contents/", "A.app/Contents/..data", "A.app/Contents/看 圖.txt"))
            .check(everythingIsIn: "A.app")
    }

    @Test(arguments: ["A.app/link/file", "A.app/LINK/file", "A.app/link/deeper/file"])
    func refusesWritingThroughALink(path: String) throws {
        let listing = try read(ZipBuilder([.link("A.app/link", to: "Contents"), .init(path: path)]))
        #expect(throws: UpdateError.self) { try listing.check(everythingIsIn: "A.app") }
    }

    @Test func refusesNamesTheFileSystemCannotTellApart() throws {
        let listing = try read(ZipBuilder("A.app/caf\u{E9}", "A.app/CAFE\u{301}"))
        #expect(throws: UpdateError.self) { try listing.check(everythingIsIn: "A.app") }
    }

    @Test func refusesAnEmptyArchive() throws {
        let listing = try read(ZipBuilder())
        #expect(throws: UpdateError.self) { try listing.check(everythingIsIn: "A.app") }
    }
}
