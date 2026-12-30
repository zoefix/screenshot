import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import UniformTypeIdentifiers

/// Takes images from elsewhere: files, the clipboard and what other apps send. Only the encoder service, which can do
/// nothing else, ever decodes them.
final class ImageOpener {
    enum Purpose { case edit, read, translate, pin }

    /// Takes over what does not go into the editor.
    var onImage: ((Purpose, ImageContent) -> Void)?

    private nonisolated static let largestFile = 300_000_000
    private static let kinds = [UTType.png, .tiff, .heic, .jpeg].map { NSPasteboard.PasteboardType($0.identifier) }
    private static let files: [NSPasteboard.ReadingOptionKey: Any] = [
        .urlReadingFileURLsOnly: true, .urlReadingContentsConformToTypes: [UTType.image.identifier],
    ]

    private let preferences: Preferences
    private let history: HistoryKeeper

    init(preferences: Preferences, history: HistoryKeeper) {
        self.preferences = preferences
        self.history = history
    }

    /// Looks only at what kind of thing is there, not at the thing itself.
    var hasClipboardImage: Bool {
        let board = NSPasteboard.general
        return board.availableType(from: Self.kinds + [.fileURL]) != nil
    }

    func openClipboard(for purpose: Purpose = .edit) {
        if !open(.general, for: purpose) { Toast.show(L("open.nothing"), symbol: "photo") }
    }

    /// False when there is no image.
    func open(_ board: NSPasteboard, for purpose: Purpose) -> Bool {
        // Finder also puts the icon of a file on the clipboard, so files come first.
        if let file = (board.readObjects(forClasses: [NSURL.self], options: Self.files) as? [URL])?.first {
            open(for: purpose) { try await Self.read(file) }
        } else if let kind = board.availableType(from: Self.kinds), let data = board.data(forType: kind) {
            open(for: purpose) { data }
        } else {
            return false
        }
        return true
    }

    func open(_ file: URL) { open(for: .edit) { try await Self.read(file) } }

    /// Something Studio got by drag and drop.
    func openImport(_ id: String) {
        let file = AppPaths.imports.appending(path: id)
        open(for: .edit) {
            defer { try? FileManager.default.removeItem(at: file) }
            return try await Self.read(file)
        }
    }

    private func open(for purpose: Purpose, _ load: @escaping @Sendable () async throws -> Data) {
        Task {
            do {
                let (bitmap, scale) = try await ImageDecoder.decode(load())
                let region = PixelRect(x: 0, y: 0, width: bitmap.width, height: bitmap.height)
                let content = ImageContent(picture: bitmap, region: region, scale: scale, origin: .zero, display: CGMainDisplayID())
                guard purpose == .edit else { return onImage?(purpose, content) ?? () }
                await history.open(history.keep(
                    content, marks: nil, style: preferences[Key.outputStyle], kind: .imported, appName: nil, bundleID: nil, apps: []))
            } catch {
                Log.app.error("Image was not opened: \(String(describing: error), privacy: .public)")
                Toast.show(L("open.failed"), symbol: "exclamationmark.triangle", seconds: 4)
            }
        }
    }

    @concurrent
    private nonisolated static func read(_ file: URL) async throws -> Data {
        let values = try file.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
        guard values.isRegularFile == true, let size = values.fileSize, size <= largestFile else { throw ExportError.unreadable }
        return try Data(contentsOf: file, options: .mappedIfSafe)
    }
}
