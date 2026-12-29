import Foundation
import ScreenshotKit

/// Update traffic: no cookies, no cache, no stored passwords, and no headers beyond the ones set here.
struct HTTPClient: Sendable {
    let source: UpdateSource
    let version: String
    private let configuration: URLSessionConfiguration

    /// Tests pass a configuration that answers requests itself.
    init(source: UpdateSource, version: String, configuration: URLSessionConfiguration = HTTPClient.isolated()) {
        self.source = source
        self.version = version
        self.configuration = configuration
    }

    static func isolated() -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieStorage = nil
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
        return configuration
    }

    /// The answer of GitHub's API about the latest release.
    func latestRelease(limit: Int) async throws -> Data {
        var request = makeRequest(source.feed, accept: "application/vnd.github+json", patience: 15)
        request.setValue("2022-11-28", forHTTPHeaderField: "X-GitHub-Api-Version")
        let transfer = Transfer(source: source, limit: limit)
        return try await transfer.run(request, in: makeSession(for: transfer, timeout: 15))
    }

    /// A small file of a release.
    func contents(of url: URL, limit: Int) async throws -> Data {
        let transfer = Transfer(source: source, limit: limit)
        return try await transfer.run(fileRequest(url), in: makeSession(for: transfer, timeout: 60))
    }

    /// Streams a file of exactly `size` bytes into `file`, which must not exist yet.
    func download(_ url: URL, to file: URL, size: Int, onProgress: @escaping @Sendable (Double) -> Void) async throws {
        do {
            try Data().write(to: file, options: .withoutOverwriting)
        } catch {
            throw UpdateError(.unknown, "Creating the download", error)
        }
        let handle = try FileHandle(forWritingTo: file)
        defer { try? handle.close() }
        let transfer = Transfer(source: source, limit: size, file: handle, onProgress: onProgress)
        _ = try await transfer.run(fileRequest(url), in: makeSession(for: transfer, timeout: 30 * 60))
        guard transfer.received == size else { throw TransferError.incomplete }
    }

    private func fileRequest(_ url: URL) -> URLRequest {
        makeRequest(url, accept: "application/octet-stream", patience: 30)
    }

    /// `patience` is how long the server may say nothing.
    private func makeRequest(_ url: URL, accept: String, patience: TimeInterval) -> URLRequest {
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: patience)
        request.httpShouldHandleCookies = false
        request.setValue(accept, forHTTPHeaderField: "Accept")
        request.setValue("\(AppIdentity.name)/\(version) (macOS)", forHTTPHeaderField: "User-Agent")
        // Left out, the system fills in the user's languages.
        request.setValue("*", forHTTPHeaderField: "Accept-Language")
        return request
    }

    private func makeSession(for transfer: Transfer, timeout: TimeInterval) -> URLSession {
        let own = (configuration.copy() as? URLSessionConfiguration) ?? configuration
        own.timeoutIntervalForResource = timeout
        return URLSession(configuration: own, delegate: transfer, delegateQueue: nil)
    }
}
