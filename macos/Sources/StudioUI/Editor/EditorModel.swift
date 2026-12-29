import AppKit
import Canvas
import EncoderKit
import Export
import Observation
import ScreenshotCore
import ScreenshotKit

/// One capture in the editor. Every change is kept a moment later, so nobody has to think about saving before closing.
@Observable
final class EditorModel {
    enum Phase: Equatable { case loading, ready, failed }

    /// Nil shows the whole image, whatever the size of the window.
    var zoom: CGFloat?
    /// The zoom in use, reported by the canvas.
    var shownZoom: CGFloat = 1
    /// Of the finished image, compared with the captured one.
    var exportScale: CGFloat = 1
    var showsInspector = true

    private(set) var phase = Phase.loading
    private(set) var entry: CaptureEntry
    /// Set while the image is being cropped.
    private(set) var crop: CropModel?
    /// Goes up with every change of the marks. Views that read them read this, too.
    private(set) var revision = 0
    /// The captured picture, turned the way the document wants it.
    @ObservationIgnored private(set) var picture: Bitmap?

    @ObservationIgnored let controller: MarkController
    @ObservationIgnored private let store: CaptureStore
    @ObservationIgnored private let preferences: Preferences
    @ObservationIgnored private var original: ImageContent?
    @ObservationIgnored private var turn: (quarters: UInt32, flipped: Bool) = (0, false)
    @ObservationIgnored private var saving: Task<Void, Never>?
    @ObservationIgnored private var hasChanges = false

    init?(_ id: String, store: CaptureStore, preferences: Preferences) {
        guard let entry = store.entry(id) else { return nil }
        self.entry = entry
        self.store = store
        self.preferences = preferences
        let size = CGSize(width: Double(entry.width) / entry.scale, height: Double(entry.height) / entry.scale)
        let stored = store.marks(of: id).flatMap { try? MarkDocument.fromJson(text: $0) }
        let document = stored.flatMap { $0.frame() == nil ? nil : $0 } ?? MarkDocument.forPicture(width: size.width, height: size.height)
        controller = MarkController(document: document, styles: MarkStyles(preferences))
        controller.onChange = { [weak self] in self?.changed() }
        controller.textLine = { [weak self] in self?.textLine(at: $0) }
    }

    func load() async {
        guard phase == .loading else { return }
        do {
            original = try await Self.read(store.image(of: entry.id), entry)
            try turnPicture()
            phase = .ready
        } catch {
            Log.studio.error("Capture was not opened: \(String(describing: error), privacy: .public)")
            phase = .failed
        }
    }

    @concurrent
    private nonisolated static func read(_ file: URL, _ entry: CaptureEntry) async throws -> ImageContent {
        try StoredImage.load(file, scale: entry.scale, isShaped: entry.isShaped)
    }

    // MARK: Picture

    var document: MarkDocument { controller.document }
    var scale: CGFloat { entry.scale }

    /// The part of the picture that is left, in points.
    var area: CGRect {
        _ = revision
        return document.frame()?.crop.rect ?? fullArea
    }

    /// Everything there is, as it would be without cropping.
    var fullArea: CGRect {
        guard let picture else { return .zero }
        return CGRect(x: 0, y: 0, width: CGFloat(picture.width) / scale, height: CGFloat(picture.height) / scale)
    }

    var isWhole: Bool { area.size == fullArea.size }

    /// The finished size in pixels, without the look around it.
    var pixels: CGSize {
        CGSize(width: (area.width * scale * exportScale).rounded(), height: (area.height * scale * exportScale).rounded())
    }

    var style: OutputStyle {
        get { entry.style }
        set {
            guard newValue != entry.style else { return }
            entry.style = newValue
            scheduleSaving()
        }
    }

    private func turnPicture() throws {
        guard let original else { return }
        let frame = document.frame(), wanted = (quarters: frame?.turns ?? 0, flipped: frame?.flipped ?? false)
        guard picture == nil || wanted != turn else { return }
        guard let turned = original.picture.turned(quarters: Int(wanted.quarters), flipped: wanted.flipped) else { throw ExportError.memory }
        picture = turned
        turn = wanted
    }

    private func textLine(at point: CGPoint) -> CGRect? {
        let scale = scale
        guard let line = picture?.read({ PixelProbe.textLine(in: $0, scale: scale, x: Int(point.x * scale), y: Int(point.y * scale)) })
        else { return nil }
        return CGRect(
            x: CGFloat(line.x) / scale, y: CGFloat(line.y) / scale, width: CGFloat(line.width) / scale, height: CGFloat(line.height) / scale)
    }

    // MARK: Changes

    private func changed() {
        do {
            try turnPicture()
        } catch {
            Log.studio.error("Picture was not turned: \(String(describing: error), privacy: .public)")
        }
        revision += 1
        if !controller.isPressed { scheduleSaving() }
    }

    func rotate() {
        document.rotate()
        changed()
    }

    func flip() {
        document.flip()
        changed()
    }

    func beginCropping() {
        guard phase == .ready, crop == nil else { return }
        controller.choose(nil)
        crop = CropModel(area: area, bounds: fullArea, scale: scale)
    }

    func endCropping(applying: Bool) {
        guard let crop else { return }
        self.crop = nil
        guard applying, crop.area != area else { return }
        document.crop(area: MarkArea(crop.area))
        changed()
    }

    // MARK: Keeping

    private func scheduleSaving() {
        guard phase == .ready else { return }
        hasChanges = true
        saving?.cancel()
        saving = Task { [weak self] in
            guard (try? await Task.sleep(for: .milliseconds(700))) != nil else { return }
            await self?.save()
        }
    }

    /// Writes what has changed. Called once more before the window closes.
    func save() async {
        guard hasChanges else { return }
        hasChanges = false
        let marks: String? = document.isEmpty() && isUntouched ? nil : document.toJson()
        entry.hasMarks = marks != nil
        let preview = try? await exporter.preview(of: finished())
        do {
            try store.update(entry, marks: marks, preview: preview)
        } catch {
            hasChanges = true
            Log.studio.error("Changes were not kept: \(String(describing: error), privacy: .public)")
        }
    }

    /// Neither turned, flipped nor cropped.
    private var isUntouched: Bool { turn.quarters == 0 && !turn.flipped && isWhole }
    /// The corners are those of the window it was captured from.
    var isShaped: Bool { entry.isShaped && isUntouched }

    // MARK: Finished image

    var settings: ExportSettings { ExportSettings(preferences, style: entry.style) }
    private var exporter: ImageExporter { ImageExporter(settings: settings, encoder: LocalEncoder()) }

    private func finished() async throws -> ImageContent {
        guard let original else { throw ExportError.unreadable }
        return try await Self.finish(original, document)
    }

    @concurrent
    private nonisolated static func finish(_ original: ImageContent, _ document: MarkDocument) async throws -> ImageContent {
        try original.edited(with: document)
    }

    func png() async throws -> Data {
        let content = try await finished().shrunk(by: exportScale)
        return try await exporter.png(exporter.prepare(content))
    }

    /// Writes the image into the user's folder, in the user's format.
    func saveFile() async throws -> URL {
        let content = try await finished().shrunk(by: exportScale), exporter = exporter
        let data = try await exporter.file(exporter.prepare(content))
        return try FileSaver(preferences).save(data, format: settings.format, context: context(content))
    }

    /// A file to hand to other apps. The system clears the folder.
    func sharedFile() async throws -> URL {
        let content = try await finished().shrunk(by: exportScale)
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let file = folder.appending(path: FileSaver(preferences).name(for: context(content))).appendingPathExtension("png")
        try await exporter.png(exporter.prepare(content)).write(to: file)
        return file
    }

    private func context(_ content: ImageContent) -> FileSaver.Context {
        FileSaver.Context(
            date: entry.date, appName: entry.appName, width: content.region.width, height: content.region.height,
            kind: entry.kind == .window ? .window : entry.kind == .display ? .display : .selection)
    }
}

/// Writes files with the system's encoders right here: this process ends with its last window and takes their memory
/// with it.
nonisolated struct LocalEncoder: ImageEncoding {
    func encode(_ picture: Bitmap, job: EncodeJob) async throws -> Data { try ImageFileWriter.write(picture.surface, job: job) }
    func convert(_ image: Data, job: EncodeJob) async throws -> Data { try ImageFileWriter.convert(image, job: job) }
}
