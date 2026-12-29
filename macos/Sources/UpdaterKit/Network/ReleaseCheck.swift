import Foundation
import ScreenshotCore
import ScreenshotKit

/// Asks for the latest published release.
struct ReleaseCheck {
    static let archiveName = "Screenshot-macOS.zip"
    static let checksumsName = "SHA256SUMS.txt"
    private static let sizeLimit = 2 << 20

    let http: HTTPClient

    /// `nil` when the running version is the newest.
    func newerRelease() async throws -> ReleaseInfo? {
        let release = try read(try await answer())
        return isNewerVersion(candidate: release.version, current: http.version) ? release : nil
    }

    private func answer() async throws -> Data {
        do {
            return try await http.latestRelease(limit: Self.sizeLimit)
        } catch TransferError.status(let code) where code == 403 || code == 429 {
            throw UpdateError(.rateLimited, "HTTP \(code)")
        } catch {
            throw UpdateError(network: error, otherwise: .server)
        }
    }

    private func read(_ answer: Data) throws -> ReleaseInfo {
        let release: Release, json = String(decoding: answer, as: UTF8.self)
        do {
            release = try parseRelease(json: json, archiveName: Self.archiveName, checksumsName: Self.checksumsName)
        } catch {
            throw UpdateError(.server, "The release is unreadable: \(error)")
        }
        guard let page = URL(string: release.page), let archive = URL(string: release.archive),
              let checksums = URL(string: release.checksums), let size = Int(exactly: release.archiveSize)
        else { throw UpdateError(.server, "The release has unusable addresses") }
        return ReleaseInfo(
            version: release.version, title: release.title, notes: release.notes, page: page,
            publishedAt: release.publishedAt.flatMap { try? Date($0, strategy: .iso8601) },
            archive: http.source.location(of: archive), archiveSize: size,
            checksums: http.source.location(of: checksums))
    }
}

extension ReleaseInfo {
    static let largestArchive = 300 << 20

    /// A release from the command line earns no more trust than one from the network.
    func checkOffer(to current: String, from source: UpdateSource) throws {
        guard isNewerVersion(candidate: version, current: current) else {
            throw UpdateError(.version, "\(version) is not newer than \(current)")
        }
        guard source.permits(archive), archive.lastPathComponent == ReleaseCheck.archiveName,
              source.permits(checksums), checksums.lastPathComponent == ReleaseCheck.checksumsName
        else { throw UpdateError(.server, "The release points to files that are not allowed") }
        guard (1...Self.largestArchive).contains(archiveSize) else {
            throw UpdateError(.server, "The archive claims \(archiveSize) bytes")
        }
    }
}
