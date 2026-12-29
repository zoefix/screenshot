import Foundation
import ScreenshotKit
import Testing
@testable import UpdaterKit

@Suite struct ReleaseCheckTests {
    private let feed = "https://api.github.com/" + UUID().uuidString

    private func makeCheck(_ answer: StubProtocol.Answer) throws -> ReleaseCheck {
        let source = try UpdateSource(environment: [UpdateSource.overrideVariable: feed])
        return ReleaseCheck(http: StubProtocol.makeClient(source, [feed: answer]))
    }

    /// What GitHub says about a release, cut down to the parts that matter.
    private func description(tag: String, page: String = "https://github.com/zoefix/screenshot/releases") -> Data {
        let files = "https://github.com/zoefix/screenshot/releases/download/v2.0.0"
        return Data("""
            {
              "tag_name": "\(tag)", "name": "Screenshot 2.0.0", "body": "- New", "html_url": "\(page)",
              "published_at": "2027-01-15T08:00:00Z", "draft": false, "prerelease": false,
              "assets": [
                {
                  "name": "Screenshot-macOS.zip", "size": 1234,
                  "browser_download_url": "\(files)/Screenshot-macOS.zip"
                },
                { "name": "SHA256SUMS.txt", "size": 87, "browser_download_url": "\(files)/SHA256SUMS.txt" }
              ]
            }
            """.utf8)
    }

    @Test func findsANewerRelease() async throws {
        let release = try await makeCheck(.init(body: description(tag: "v2.0.0"))).newerRelease()
        #expect(release?.version == "2.0.0")
        #expect(release?.title == "Screenshot 2.0.0")
        #expect(release?.notes == "- New")
        #expect(release?.archiveSize == 1234)
        #expect(release?.archive.lastPathComponent == "Screenshot-macOS.zip")
        #expect(release?.checksums.lastPathComponent == "SHA256SUMS.txt")
        #expect(release?.publishedAt == Date(timeIntervalSince1970: 1_800_000_000))
    }

    @Test(arguments: ["v1.0.0", "v0.9.0"]) func offersNothingThatIsNotNewer(tag: String) async throws {
        let release = try await makeCheck(.init(body: description(tag: tag))).newerRelease()
        #expect(release == nil)
    }

    @Test func refusesAPageElsewhere() async throws {
        let check = try makeCheck(.init(body: description(tag: "v2.0.0", page: "https://example.com/")))
        let error = await #expect(throws: UpdateError.self) { try await check.newerRelease() }
        #expect(error?.failure == .server)
    }

    @Test func expectsTheFilesNextToALocalFeed() async throws {
        let folder = "http://127.0.0.1:8123/" + UUID().uuidString, feed = folder + "/latest.json"
        let source = try UpdateSource(environment: [UpdateSource.overrideVariable: feed])
        let client = StubProtocol.makeClient(source, [feed: .init(body: description(tag: "v2.0.0"))])
        let release = try await ReleaseCheck(http: client).newerRelease()
        #expect(release?.archive.absoluteString == folder + "/Screenshot-macOS.zip")
        #expect(release?.checksums.absoluteString == folder + "/SHA256SUMS.txt")
    }

    static let mishaps: [(StubProtocol.Answer, UpdateFailure)] = [
        (.init(status: 403), .rateLimited), (.init(status: 429), .rateLimited), (.init(status: 500), .server),
        (.init(body: Data("<html>".utf8)), .server), (.init(body: Data("{}".utf8)), .server),
        (.init(error: .notConnectedToInternet), .offline), (.init(error: .dnsLookupFailed), .offline),
        (.init(error: .timedOut), .server),
    ]

    @Test(arguments: ReleaseCheckTests.mishaps)
    func explainsWhatWentWrong(answer: StubProtocol.Answer, failure: UpdateFailure) async throws {
        let check = try makeCheck(answer)
        let error = await #expect(throws: UpdateError.self) { try await check.newerRelease() }
        #expect(error?.failure == failure)
    }
}

@Suite struct OfferTests {
    private func objection(to release: ReleaseInfo, current: String = "1.0.0") throws -> UpdateFailure? {
        let source = try UpdateSource(environment: [:])
        do {
            try release.checkOffer(to: current, from: source)
            return nil
        } catch let error as UpdateError {
            return error.failure
        }
    }

    @Test func acceptsANewerRelease() throws {
        let failure = try objection(to: release())
        #expect(failure == nil)
    }

    @Test(arguments: ["2.0.0", "2.0.1", "3.0.0"]) func refusesDowngrades(current: String) throws {
        let failure = try objection(to: release(), current: current)
        #expect(failure == .version)
    }

    @Test func refusesFilesElsewhereOrOfOtherNames() throws {
        for offer in [
            release(archive: "https://example.com/Screenshot-macOS.zip"),
            release(archive: "https://github.com/a/Other.zip"),
            release(checksums: "http://github.com/a/SHA256SUMS.txt"),
            release(checksums: "https://github.com/a/sums.txt"),
        ] {
            let failure = try objection(to: offer)
            #expect(failure == .server)
        }
    }

    @Test(arguments: [-1, 0, (300 << 20) + 1]) func refusesAbsurdSizes(size: Int) throws {
        let failure = try objection(to: release(size: size))
        #expect(failure == .server)
    }
}
