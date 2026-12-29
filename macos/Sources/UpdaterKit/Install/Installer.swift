import Foundation
import ScreenshotCore
import ScreenshotKit

/// Downloads a release, makes sure it is what it claims to be, and hands over to `Replacement`.
struct Installer: Sendable {
    /// Room for the archive and for unpacking it, which roughly triples it.
    private static let spacePerArchive = 5
    private static let longestChecksums = 1 << 20

    let app: URL
    let http: HTTPClient
    let report: EventPrinter

    /// Returns only by throwing: on success this process has become the one that replaces the app.
    func install(_ release: ReleaseInfo) async throws -> Never {
        try release.checkOffer(to: http.version, from: http.source)
        let signer = try Signer.current()
        try signer.check(http.source)
        try checkPlace()

        let workspace = try Workspace.create(for: app)
        do {
            try workspace.requireSpace(for: release.archiveSize * Self.spacePerArchive)
            report(.downloading(fraction: 0))
            let expected = try await publishedChecksum(of: release)
            try await download(release, to: workspace)
            report(.verifying)
            guard try FileDigest.sha256(of: workspace.archive) == expected else {
                throw UpdateError(.checksum, "The archive does not match its checksum")
            }
            try await Unpacker.unpack(in: workspace)
            try await workspace.candidate.check(isVersion: release.version, newerThan: http.version, signedBy: signer)
            try Task.checkCancellation()
            try Replacement.takeOver(app: app, workspace: workspace, version: release.version)
        } catch {
            workspace.remove()
            throw error
        }
    }

    /// Finds out before the download whether the app can be replaced at all. One that was opened where the browser put
    /// it cannot: the system runs a read-only copy of it.
    private func checkPlace() throws {
        guard app.pathExtension == "app" else { throw UpdateError(.unknown, "The updater is not part of an app") }
        let places = [app.deletingLastPathComponent(), app]
        guard places.allSatisfy({ FileManager.default.isWritableFile(atPath: $0.path) }) else {
            throw UpdateError(.notWritable, "The app or its folder is not writable")
        }
    }

    private func download(_ release: ReleaseInfo, to workspace: Workspace) async throws {
        do {
            try await http.download(release.archive, to: workspace.archive, size: release.archiveSize) { fraction in
                report(.downloading(fraction: fraction))
            }
        } catch {
            throw UpdateError(network: error, otherwise: .download)
        }
    }

    private func publishedChecksum(of release: ReleaseInfo) async throws -> String {
        let sums: String
        do {
            let answer = try await http.contents(of: release.checksums, limit: Self.longestChecksums)
            sums = String(decoding: answer, as: UTF8.self)
        } catch {
            throw UpdateError(network: error, otherwise: .download)
        }
        guard let sum = checksum(sums: sums, fileName: ReleaseCheck.archiveName) else {
            throw UpdateError(.checksum, "The release has no checksum for the archive")
        }
        return sum.lowercased()
    }
}
