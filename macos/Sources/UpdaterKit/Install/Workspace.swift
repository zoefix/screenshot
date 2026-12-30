import Foundation
import ScreenshotKit

/// A folder only this user can enter, on the same volume as the app, so that a new version can move into place in one
/// step. Everything an update writes lives in it and goes with it.
struct Workspace: Equatable, Sendable {
    let url: URL

    static func create(for app: URL) throws -> Workspace {
        let manager = FileManager.default
        do {
            let workspace = Workspace(url: try manager.url(
                for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: app, create: true))
            do {
                try manager.setAttributes([.posixPermissions: 0o700], ofItemAtPath: workspace.url.path)
                try manager.createDirectory(at: workspace.unpacked, withIntermediateDirectories: false)
            } catch {
                workspace.remove()
                throw error
            }
            return workspace
        } catch {
            throw UpdateError(.notWritable, "Creating a folder for the update", error)
        }
    }

    /// The workspace that `program`, the copy of the updater, runs in.
    static func holding(_ program: URL?) throws -> Workspace {
        guard let program else { throw UpdateError(.unknown, "The updater has no file") }
        let workspace = Workspace(url: program.deletingLastPathComponent())
        let attributes = try? FileManager.default.attributesOfItem(atPath: workspace.url.path)
        guard program.lastPathComponent == workspace.updater.lastPathComponent,
              (attributes?[.ownerAccountID] as? NSNumber)?.uint32Value == getuid(),
              (attributes?[.posixPermissions] as? NSNumber)?.intValue == 0o700
        else { throw UpdateError(.unknown, "The updater is not in a folder of its own") }
        return workspace
    }

    var archive: URL { url.appending(path: "download.zip") }
    var unpacked: URL { url.appending(path: "unpacked", directoryHint: .isDirectory) }
    var updater: URL { url.appending(path: "screenshot-updater") }
    /// What the updater shares with the other programs of the app. It also looks for that next to itself.
    var libraries: [URL] { Self.libraryNames.map { url.appending(path: $0) } }
    /// The name inside the archive, whatever the installed app is called.
    var candidate: Candidate { Candidate(app: unpacked.appending(path: Self.appName, directoryHint: .isDirectory)) }
    var previousApp: URL { url.appending(path: "previous.app", directoryHint: .isDirectory) }

    static let appName = AppIdentity.name + ".app"
    static let libraryNames = ["libscreenshot_core.dylib", "libScreenshotKit.dylib"]

    func requireSpace(for bytes: Int) throws {
        let keys: Set<URLResourceKey> = [.volumeAvailableCapacityKey, .volumeAvailableCapacityForImportantUsageKey]
        guard let values = try? url.resourceValues(forKeys: keys), let empty = values.volumeAvailableCapacity else {
            return
        }
        // The second figure adds what the system would clear away, but is zero on volumes where it never does.
        let free = max(Int64(empty), values.volumeAvailableCapacityForImportantUsage ?? 0)
        if free < Int64(bytes) { throw UpdateError(.diskSpace, "\(free) bytes are free, \(bytes) are needed") }
    }

    /// Removes only what an update puts here. The folder itself stays should anything else be in it.
    func remove() {
        for item in [archive, unpacked, previousApp, updater] + libraries { try? FileManager.default.removeItem(at: item) }
        rmdir(url.path)
    }
}
