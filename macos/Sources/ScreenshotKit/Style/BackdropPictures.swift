import Foundation

/// The user's own pictures behind images, a file for each. The app has written all of them itself, so everybody may read them.
public struct BackdropPictures: Sendable {
    /// Pixels. No canvas needs more to be covered, and what is behind something else need not be sharp.
    public static let longestSide = 5120
    /// What they are written as.
    public static let format = ImageFormat.heic, quality = 0.9

    private let other: URL?

    /// Checks have a folder of their own.
    public init(folder: URL? = nil) { other = folder }

    public var folder: URL { other ?? AppPaths.backdrops }

    /// Nil when there is no such picture.
    public func file(_ id: String) -> URL? {
        guard let name = Self.name(of: id) else { return nil }
        let file = folder.appending(path: name)
        return FileManager.default.fileExists(atPath: file.path) ? file : nil
    }

    /// `data` is what the encoder has written. Nobody ever finds only a part of it.
    public func add(_ data: Data, as id: String) throws {
        guard let name = Self.name(of: id) else { throw CocoaError(.fileWriteInvalidFileName) }
        let file = folder.appending(path: name)
        try data.write(to: file, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }

    /// Removes the pictures that nobody needs. Those of the last minute stay in any case: the preferences may not know yet about one that
    /// has just arrived, and an image may still be on its way with the one before.
    public func clean(keeping ids: Set<String>, olderThan age: TimeInterval = 60) {
        let manager = FileManager.default, end = Date(timeIntervalSinceNow: -age), needed = Set(ids.compactMap(Self.name))
        let files = try? manager.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.contentModificationDateKey])
        for file in files ?? [] where !needed.contains(file.lastPathComponent) {
            let written = try? file.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate
            if let written, written < end { try? manager.removeItem(at: file) }
        }
    }

    /// It becomes part of a path, so nothing but an identifier may pass.
    private static func name(of id: String) -> String? { UUID(uuidString: id).map { "\($0.uuidString).\(format.fileExtension)" } }
}

extension Preferences {
    /// The pictures behind images that the settings or a preset still need. Captures in the history have none of their own: they follow
    /// the settings.
    public var neededBackdropPictures: Set<String> {
        let kept = self[Key.stylePresets].all.compactMap(\.settings.picture)
        return Set(kept + [self[Key.backdropPicture]])
    }
}
