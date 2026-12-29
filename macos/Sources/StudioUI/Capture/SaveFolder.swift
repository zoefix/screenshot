import Foundation
import ScreenshotKit

/// The folder screenshots are saved in, as the preferences describe it.
nonisolated struct SaveFolder: Equatable, Sendable {
    /// Empty stands for the default folder.
    let path: String

    var isDefault: Bool { path.isEmpty }

    var url: URL {
        guard !isDefault else { return AppPaths.defaultSaveFolder }
        return URL(filePath: (path as NSString).expandingTildeInPath, directoryHint: .isDirectory)
    }

    var displayPath: String { (url.path as NSString).abbreviatingWithTildeInPath }

    /// The default folder appears with the first screenshot, any other one has to be there.
    var isMissing: Bool { !isDefault && !Self.isFolder(url) }

    /// What to store for a folder the user picked, or nil when nothing can be saved in it.
    static func path(for chosen: URL) -> String? {
        let folder = chosen.standardizedFileURL
        guard isFolder(folder), FileManager.default.isWritableFile(atPath: folder.path) else { return nil }
        return folder.path == AppPaths.defaultSaveFolder.standardizedFileURL.path ? "" : folder.path
    }

    private static func isFolder(_ url: URL) -> Bool {
        var isDirectory: ObjCBool = false
        return FileManager.default.fileExists(atPath: url.path, isDirectory: &isDirectory) && isDirectory.boolValue
    }
}
