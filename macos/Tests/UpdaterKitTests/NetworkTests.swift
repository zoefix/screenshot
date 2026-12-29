import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import UpdaterKit

@Suite struct UpdateSourceTests {
    private func makeSource(_ feed: String) throws -> UpdateSource {
        try UpdateSource(environment: [UpdateSource.overrideVariable: feed])
    }

    @Test(arguments: [nil, ""]) func asksGitHubByDefault(feed: String?) throws {
        let source = try UpdateSource(environment: feed.map { [UpdateSource.overrideVariable: $0] } ?? [:])
        #expect(source.feed.absoluteString == "https://api.github.com/repos/zoefix/screenshot/releases/latest")
        #expect(!source.isLocal)
    }

    @Test func allowsAFeedOnThisMac() throws {
        let source = try makeSource("http://127.0.0.1:8123/latest.json")
        #expect(source.isLocal)
        #expect(source.permits(URL(string: "http://127.0.0.1:9000/Screenshot-macOS.zip")))
        #expect(!source.permits(URL(string: "https://github.com/a")))
    }

    @Test(arguments: [
        "http://localhost/latest", "http://127.0.0.1.example.com/latest", "http://192.168.1.2/latest",
        "http://me@127.0.0.1/latest", "https://example.com/latest", "http://api.github.com/latest", "file:///etc/hosts",
        "latest", "//",
    ])
    func refusesOtherFeeds(feed: String) {
        #expect(throws: UpdateError.self) { try makeSource(feed) }
    }

    @Test func staysAtGitHub() throws {
        let source = try UpdateSource(environment: [:])
        #expect(source.permits(URL(string: "https://release-assets.githubusercontent.com/file?token=1")))
        #expect(!source.permits(URL(string: "http://127.0.0.1/file")))
        #expect(!source.permits(URL(string: "http://github.com/file")))
        #expect(!source.permits(nil))
        let file = try #require(URL(string: "https://github.com/a/Screenshot-macOS.zip"))
        #expect(source.location(of: file) == file)
    }
}

@Suite struct HTTPClientTests {
    private let folder: TemporaryFolder
    private let address = "https://github.com/" + UUID().uuidString
    private var url: URL { URL(string: address)! }

    init() throws { folder = try TemporaryFolder() }

    private func makeClient(_ answers: [String: StubProtocol.Answer]) throws -> HTTPClient {
        StubProtocol.makeClient(try UpdateSource(environment: [:]), answers)
    }

    @Test func sendsNothingAboutTheUser() async throws {
        let feed = "https://api.github.com/" + UUID().uuidString, body = Data("{}".utf8)
        let source = try UpdateSource(environment: [UpdateSource.overrideVariable: feed])
        let client = StubProtocol.makeClient(source, [feed: .init(headers: ["Set-Cookie": "a=b"], body: body)])
        let answer = try await client.latestRelease(limit: 10)
        #expect(answer == body)

        let headers = StubProtocol.request(to: feed)?.allHTTPHeaderFields ?? [:]
        #expect(headers["Accept"] == "application/vnd.github+json")
        #expect(headers["X-GitHub-Api-Version"] == "2022-11-28")
        #expect(headers["User-Agent"] == "Screenshot/1.0.0 (macOS)")
        #expect(headers["Accept-Language"] == "*")
        #expect(headers["Cookie"] == nil && headers["Authorization"] == nil)
    }

    @Test func followsRedirectsWithinTheAllowedHosts() async throws {
        let target = "https://objects.githubusercontent.com/" + UUID().uuidString, body = Data("sums".utf8)
        let client = try makeClient([address: .init(redirect: target), target: .init(body: body)])
        let answer = try await client.contents(of: url, limit: 100)
        #expect(answer == body)
    }

    @Test(arguments: ["https://example.com/file", "http://github.com/file", "http://127.0.0.1/file"])
    func refusesRedirectsElsewhere(target: String) async throws {
        let client = try makeClient([address: .init(redirect: target), target: .init(body: Data("evil".utf8))])
        await #expect(throws: TransferError.forbidden) { try await client.contents(of: url, limit: 100) }
    }

    @Test func refusesOtherAddressesWithoutAsking() async throws {
        let elsewhere = "https://example.com/" + UUID().uuidString
        let client = try makeClient([elsewhere: .init()]), url = URL(string: elsewhere)!
        await #expect(throws: TransferError.forbidden) { try await client.contents(of: url, limit: 100) }
        #expect(StubProtocol.request(to: elsewhere) == nil)
    }

    @Test func reportsTheStatus() async throws {
        let client = try makeClient([address: .init(status: 404, body: Data("Not Found".utf8))])
        await #expect(throws: TransferError.status(404)) { try await client.contents(of: url, limit: 100) }
    }

    @Test(arguments: [[:], ["Content-Length": "101"]]) func stopsAtTheLimit(headers: [String: String]) async throws {
        let client = try makeClient([address: .init(headers: headers, body: Data(repeating: 1, count: 101))])
        await #expect(throws: TransferError.tooLarge) { try await client.contents(of: url, limit: 100) }
    }

    @Test func downloadsAFileAndReportsProgress() async throws {
        let content = Data((0..<100_000).map { UInt8($0 % 251) }), file = folder.url.appending(path: "download")
        let client = try makeClient([address: .init(body: content)]), log = ProgressLog()
        try await client.download(url, to: file, size: content.count) { log.add($0) }
        let written = try Data(contentsOf: file)
        #expect(written == content)
        #expect(log.values.last == 1)
        #expect(log.values == log.values.sorted())
    }

    @Test(arguments: [(51, TransferError.incomplete), (49, TransferError.tooLarge)])
    func refusesFilesOfAnotherSize(size: Int, reason: TransferError) async throws {
        let client = try makeClient([address: .init(body: Data(repeating: 1, count: 50))])
        let file = folder.url.appending(path: "download")
        await #expect(throws: reason) { try await client.download(url, to: file, size: size) { _ in } }
    }

    @Test func reportsABrokenConnection() async throws {
        let half = Data(repeating: 1, count: 50), file = folder.url.appending(path: "download")
        let client = try makeClient([address: .init(body: half, error: .networkConnectionLost)])
        let error = await #expect(throws: URLError.self) {
            try await client.download(url, to: file, size: 100) { _ in }
        }
        #expect(error?.code == .networkConnectionLost)
    }

    @Test func neverOverwritesAFile() async throws {
        let mine = Data("mine".utf8), file = try folder.write(mine, to: "download")
        let client = try makeClient([address: .init(body: Data("new".utf8))])
        await #expect(throws: UpdateError.self) { try await client.download(url, to: file, size: 3) { _ in } }
        let content = try Data(contentsOf: file)
        #expect(content == mine)
    }

    @Test(.timeLimit(.minutes(1))) func canBeCancelled() async throws {
        let client = try makeClient([address: .init(neverEnds: true)]), target = url
        let task = Task { try await client.contents(of: target, limit: 100) }
        while StubProtocol.request(to: address) == nil { try await Task.sleep(for: .milliseconds(5)) }
        task.cancel()
        await #expect(throws: (any Error).self) { try await task.value }
    }
}

private final class ProgressLog: Sendable {
    private let state = Mutex<[Double]>([])
    var values: [Double] { state.withLock { $0 } }
    func add(_ value: Double) { state.withLock { $0.append(value) } }
}
