import Foundation
import ScreenshotCore
import ScreenshotKit

/// Where releases are announced, and which addresses an update may touch on its way.
struct UpdateSource: Equatable, Sendable {
    /// Replaces the feed in tests. The rules about signatures stay the same.
    static let overrideVariable = "SCREENSHOT_UPDATE_FEED"
    static let releases = URL(string: "https://api.github.com/repos/\(AppIdentity.repository)/releases/latest")!

    let feed: URL
    /// The feed is a file on this Mac, and the files of the release lie next to it.
    let isLocal: Bool

    init(environment: [String: String] = ProcessInfo.processInfo.environment) throws {
        guard let text = environment[Self.overrideVariable], !text.isEmpty else {
            feed = Self.releases
            isLocal = false
            return
        }
        guard let url = URL(string: text) else {
            throw UpdateError(.server, "\(Self.overrideVariable) is not an address")
        }
        feed = url
        isLocal = Self.isOnThisMac(url)
        guard permits(url) else {
            throw UpdateError(.server, "\(Self.overrideVariable) is neither at GitHub nor on 127.0.0.1")
        }
    }

    /// Where to get a file that the feed gives an address at GitHub.
    func location(of file: URL) -> URL {
        isLocal ? feed.deletingLastPathComponent().appending(path: file.lastPathComponent) : file
    }

    func permits(_ url: URL?) -> Bool {
        guard let url else { return false }
        return isLocal ? Self.isOnThisMac(url) : isTrustedDownload(url: url.absoluteString)
    }

    private static func isOnThisMac(_ url: URL) -> Bool {
        url.scheme == "http" && url.host() == "127.0.0.1" && url.user() == nil && url.password() == nil
    }
}
