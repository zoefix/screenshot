import Foundation
import ScreenshotCore
import ScreenshotKit

/// An unpacked app that wants to replace the installed one.
struct Candidate: Sendable {
    let app: URL

    func check(isVersion version: String, newerThan installed: String, signedBy signer: Signer) async throws {
        try checkFiles()
        let info = try BundleInfo(of: app)
        guard info.identifier == AppIdentity.bundleID, info.type == "APPL" else {
            throw UpdateError(.archive, "The archive holds a different app")
        }
        guard info.version == version else {
            throw UpdateError(.version, "The app is version \(info.version.prefix(40)), the release \(version)")
        }
        guard isNewerVersion(candidate: version, current: installed) else {
            throw UpdateError(.version, "\(version) is not newer than \(installed)")
        }
        guard info.runsOnThisSystem else {
            throw UpdateError(.version, "\(version) needs macOS \(info.minimumSystem.prefix(40))")
        }
        try await signer.check(app)
    }

    /// Only files, folders and links that lead further down, so that following one never leaves the app.
    private func checkFiles() throws {
        let manager = FileManager.default
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .isDirectoryKey, .isSymbolicLinkKey]
        let root = try? app.resourceValues(forKeys: keys)
        guard root?.isDirectory == true, root?.isSymbolicLink != true else {
            throw UpdateError(.archive, "The archive holds no app")
        }
        var failure: (any Error)?
        let onError = { (_: URL, error: any Error) -> Bool in
            failure = error
            return false
        }
        guard let files = manager.enumerator(at: app, includingPropertiesForKeys: nil, errorHandler: onError) else {
            throw UpdateError(.archive, "The new version is unreadable")
        }
        while let file = files.nextObject() as? URL {
            let values = try file.resourceValues(forKeys: keys)
            if values.isSymbolicLink == true {
                let target = try manager.destinationOfSymbolicLink(atPath: file.path)
                guard !target.hasPrefix("/"), !target.split(separator: "/").contains("..") else {
                    throw UpdateError(.archive, "The app has a link that leaves it")
                }
            } else if values.isRegularFile != true, values.isDirectory != true {
                throw UpdateError(.archive, "The app has something that is no file")
            }
        }
        if let failure { throw UpdateError(.archive, "Reading the new version", failure) }
    }
}
