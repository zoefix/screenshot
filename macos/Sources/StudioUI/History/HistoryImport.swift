import Foundation
import ScreenshotKit
import UniformTypeIdentifiers

/// Takes images from other apps. Here they are only copied, never decoded: that is up to a service that can do nothing
/// else, which the resident app asks.
nonisolated enum HistoryImport {
    static let types: [UTType] = [.fileURL, .image]
    /// Each of them opens a window.
    static let mostAtOnce = 10
    private static let largest = 300_000_000
    /// Seconds. The resident app comes for a copy at once, or not at all.
    private static let lifetime: TimeInterval = 3600

    /// Begins at once, because what is dragged may be gone a moment later. Ends with the identifier of the copy in
    /// `AppPaths.imports`, or with nil when this is no image.
    @MainActor
    static func take(_ provider: NSItemProvider, _ done: @escaping @MainActor @Sendable (String?) -> Void) {
        let isFile = provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier)
        let image = provider.registeredTypeIdentifiers.first { UTType($0)?.conforms(to: .image) == true }
        guard let type = isFile ? UTType.fileURL.identifier : image else { return done(nil) }
        _ = provider.loadDataRepresentation(forTypeIdentifier: type) { data, _ in
            let id = data.flatMap { data in isFile ? copyFile(at: data) : keep(data) }
            Task { @MainActor in done(id) }
        }
    }

    /// The Finder may name a file by its number instead of its path.
    private static func copyFile(at address: Data) -> String? {
        let file = URL(dataRepresentation: address, relativeTo: nil, isAbsolute: true)
        return file.flatMap { copy(($0 as NSURL).filePathURL ?? $0) }
    }

    static func copy(_ file: URL, into folder: URL = AppPaths.imports) -> String? {
        let file = file.resolvingSymlinksInPath()
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .fileSizeKey, .contentTypeKey]
        guard file.isFileURL, let values = try? file.resourceValues(forKeys: keys), values.isRegularFile == true,
              values.contentType?.conforms(to: .image) == true, let size = values.fileSize, size <= largest,
              let data = try? Data(contentsOf: file, options: .mappedIfSafe) else { return nil }
        return keep(data, in: folder)
    }

    static func keep(_ data: Data, in folder: URL = AppPaths.imports) -> String? {
        guard !data.isEmpty, data.count <= largest else { return nil }
        removeOld(from: folder)
        let id = UUID().uuidString
        do {
            try data.write(to: folder.appending(path: id), options: .withoutOverwriting)
            return id
        } catch {
            Log.studio.error("Image was not taken over: \(error.localizedDescription, privacy: .public)")
            return nil
        }
    }

    /// Copies that nobody has come for, for example because the resident app was not running.
    private static func removeOld(from folder: URL) {
        let manager = FileManager.default, end = Date(timeIntervalSinceNow: -lifetime)
        let files = try? manager.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.creationDateKey])
        for file in files ?? [] {
            let created = try? file.resourceValues(forKeys: [.creationDateKey]).creationDate
            if let created, created < end { try? manager.removeItem(at: file) }
        }
    }
}
