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
    private let backdrops: BackdropPictures
    private let makeBackdrop: @Sendable (Data) async throws -> Data

    /// `makeBackdrop` turns the image in a file into another file that is fit to lie behind images.
    init(
        preferences: Preferences, history: HistoryKeeper, backdrops: BackdropPictures = BackdropPictures(),
        makeBackdrop: @escaping @Sendable (Data) async throws -> Data = { try await ImageOpener.backdrop(of: $0) }
    ) {
        self.preferences = preferences
        self.history = history
        self.backdrops = backdrops
        self.makeBackdrop = makeBackdrop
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

    /// The same, but it is to lie behind images from now on, which `Key.backdropPicture` tells.
    func importBackdrop(_ id: String) {
        Task {
            do {
                try await takeBackdrop(AppPaths.imports.appending(path: id), as: id)
                await cleanBackdrops()
            } catch {
                refuse(error)
            }
        }
    }

    /// Studio takes the end of the file for the end of the work, so everything else has to be done by then.
    func takeBackdrop(_ file: URL, as id: String) async throws {
        defer { try? FileManager.default.removeItem(at: file) }
        try await Self.keep(file, as: id, in: backdrops, makeBackdrop)
        preferences[Key.backdropPicture] = id
        preferences[Key.backdrop] = .picture
    }

    /// Later, because an image may still be on its way with the picture that was there before.
    private func cleanBackdrops() async {
        try? await Task.sleep(for: .seconds(90))
        let backdrops = backdrops, needed = preferences.neededBackdropPictures
        await Task.detached(priority: .utility) { backdrops.clean(keeping: needed) }.value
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
                refuse(error)
            }
        }
    }

    private func refuse(_ error: any Error) {
        // Errors of the system would name the file.
        let system = error as NSError, reason = (error as? ExportError).map { String(describing: $0) } ?? "\(system.domain) \(system.code)"
        Log.app.error("Image was not opened: \(reason, privacy: .public)")
        Toast.show(L("open.failed"), symbol: "exclamationmark.triangle", seconds: 4)
    }

    @concurrent
    private nonisolated static func keep(
        _ file: URL, as id: String, in backdrops: BackdropPictures, _ makeBackdrop: @Sendable (Data) async throws -> Data
    ) async throws {
        try backdrops.add(await makeBackdrop(read(file)), as: id)
    }

    /// The encoder service decodes it and writes it anew, no larger than it has to be.
    @concurrent
    nonisolated static func backdrop(of data: Data) async throws -> Data {
        let picture = try fitted(await ImageDecoder.decode(data).0)
        let job = EncodeJob(
            format: BackdropPictures.format, quality: BackdropPictures.quality, pixelsPerPoint: 1,
            colorProfile: picture.colorSpace.copyICCData() as Data?)
        return try await EncoderClient().encode(picture, job: job)
    }

    /// The large one, which may take up hundreds of megabytes, is gone right after this.
    nonisolated static func fitted(_ picture: Bitmap) throws -> Bitmap {
        let region = PixelRect(x: 0, y: 0, width: picture.width, height: picture.height)
        let content = ImageContent(picture: picture, region: region, scale: 1, origin: .zero, display: CGMainDisplayID())
        return try content.shrunk(by: CGFloat(BackdropPictures.longestSide) / CGFloat(max(picture.width, picture.height))).picture
    }

    @concurrent
    private nonisolated static func read(_ file: URL) async throws -> Data {
        let values = try file.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
        guard values.isRegularFile == true, let size = values.fileSize, size <= largestFile else { throw ExportError.unreadable }
        return try Data(contentsOf: file, options: .mappedIfSafe)
    }
}
