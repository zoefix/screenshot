import AppKit
import Export
import ScreenshotCore
import ScreenshotKit

/// Brings a finished image to the clipboard, to a file and to the thumbnail.
final class ImageDelivery {
    private let preferences: Preferences
    private let encoder: any ImageEncoding
    private let thumbnails: ThumbnailStack
    private let pasteboard: NSPasteboard
    private let recent: RecentFiles
    /// For checks: called when everything about one image is done.
    var onDelivered: ((Result<URL?, any Error>) -> Void)?

    init(
        preferences: Preferences, encoder: any ImageEncoding, thumbnails: ThumbnailStack, pasteboard: NSPasteboard = .general,
        recent: RecentFiles = RecentFiles()
    ) {
        self.preferences = preferences
        self.encoder = encoder
        self.thumbnails = thumbnails
        self.pasteboard = pasteboard
        self.recent = recent
    }

    /// What to do with an image, whatever it comes from.
    struct Order: Sendable {
        var style: OutputStyle
        var saves = false
        var copies = true
        var kind = FileSaver.Kind.selection
        var appName: String?
        /// Desktop points: the thumbnail flies from here to its corner.
        var place: CGRect
    }

    func deliver(_ selection: Selection, using loader: ContentLoader) {
        let isDisplay = selection.displays.contains { $0.frame == selection.rect }
        let order = Order(
            style: selection.style, saves: selection.action == .save, copies: selection.action == .copy || preferences[Key.copyWhenSaving],
            kind: selection.window != nil ? .window : isDisplay ? .display : .selection, appName: selection.appName, place: selection.rect)
        // Several areas are several images, in the order they were drawn, but one copy.
        deliver(order, (selection.others.map(selection.alone) + [selection]).map { part in
            (part.rect, { try await loader.load(part) })
        })
    }

    func deliver(_ order: Order, _ load: @escaping @Sendable () async throws -> ImageContent) { deliver(order, [(order.place, load)]) }

    private func deliver(_ order: Order, _ parts: [(place: CGRect, load: @Sendable () async throws -> ImageContent)]) {
        let settings = ExportSettings(preferences, style: order.style), saver = FileSaver(preferences)
        let previews = preferences[Key.showThumbnail] ? recent : nil
        let exporter = ImageExporter(settings: settings, encoder: encoder)
        Task {
            do {
                var copied: [Data] = [], saved: URL?
                for part in parts {
                    let content = try await part.load()
                    let context = FileSaver.Context(
                        date: Date(), appName: order.appName, width: content.region.width, height: content.region.height, kind: order.kind)
                    let result = try await Self.work(
                        content, exporter, saver, context, saves: order.saves, copies: order.copies, previews: previews)
                    if order.copies, let png = result.png { copied.append(png) }
                    saved = result.saved ?? saved
                    show(result, size: content.size, context, settings, from: part.place)
                }
                if !copied.isEmpty { copy(copied) }
                if !preferences[Key.onboardingDone] { preferences[Key.practiceCaptures] += 1 }
                onDelivered?(.success(saved))
            } catch {
                report(error, folder: saver.folder)
            }
        }
    }

    /// A long capture, whose pixels only the encoder service has.
    func deliver(_ selection: Selection, area: CGRect, display: Display, from client: StitchClient) async throws {
        let settings = ExportSettings(preferences, style: selection.style)
        let export = StitchExport(
            look: ExportLook(settings.look, contentSize: area.size),
            file: EncodeJob(
                format: .png, quality: 1, pixelsPerPoint: settings.scale == .single ? 1 : display.scale,
                colorProfile: settings.colorSpace(of: display.id).copyICCData() as Data?),
            isReduced: settings.scale == .single)
        var backdrop: Bitmap?
        if settings.look.backdrop == .wallpaper {
            let size = (width: Int(display.frame.width * display.scale), height: Int(display.frame.height * display.scale))
            backdrop = await Wallpaper.picture(for: display.id, covering: size, colorSpace: settings.colorSpace(of: display.id))
        }
        let limit = ThumbnailLayout.pixelLimit
        let preview = await client.preview(size: CGSize(width: limit.width, height: limit.width * 8))
        let png = try await client.finish(export, backdrop: backdrop)
        copy([png])
        guard preferences[Key.showThumbnail], let preview else { return }
        let factor = area.width / max(preview.size.width, 1)
        let size = CGSize(width: preview.size.width * factor, height: preview.size.height * factor)
        let context = FileSaver.Context(
            date: Date(), appName: selection.appName, width: Int(size.width * display.scale), height: Int(size.height * display.scale),
            kind: .selection)
        let name = FileSaver(preferences).name(for: context), recent = recent
        let file = try await Task.detached { try recent.store(png, name: name) }.value
        show(Work(saved: nil, recent: file, preview: preview), size: size, context, settings, from: area)
    }

    private func show(_ work: Work, size: CGSize, _ context: FileSaver.Context, _ settings: ExportSettings, from place: CGRect) {
        guard let preview = work.preview, let file = work.recent else { return }
        thumbnails.add(Thumbnail(
            image: preview, size: size, file: file, savedFile: work.saved, context: context, settings: settings, origin: place))
    }

    private func report(_ error: any Error, folder: URL) {
        if case CaptureError.noPermission = error {
            StudioLink.show(.onboarding)
        } else {
            Log.output.error("Image was not finished: \(String(describing: error), privacy: .public)")
            Toast.show(SaveMessage.text(for: error, folder: folder), symbol: "exclamationmark.triangle", seconds: 5)
        }
        onDelivered?(.failure(error))
    }

    /// Saves what a thumbnail shows, in the user's format.
    func save(_ thumbnail: Thumbnail) async -> URL? {
        let saver = FileSaver(preferences), encoder = encoder
        do {
            return try await Self.save(thumbnail, saver, encoder)
        } catch {
            Log.output.error("Thumbnail was not saved: \(String(describing: error), privacy: .public)")
            Toast.show(SaveMessage.text(for: error, folder: saver.folder), symbol: "exclamationmark.triangle", seconds: 5)
            return nil
        }
    }

    func copy(_ thumbnail: Thumbnail) {
        guard let png = try? Data(contentsOf: thumbnail.file, options: .mappedIfSafe) else { return }
        copy([png])
    }

    private func copy(_ images: [Data]) {
        pasteboard.clearContents()
        pasteboard.writeObjects(images.map { png in
            let item = NSPasteboardItem()
            item.setData(png, forType: .png)
            return item
        })
    }

    private struct Work: Sendable {
        var png: Data?
        var saved: URL?
        var recent: URL?
        var preview: Bitmap?
    }

    @concurrent
    private nonisolated static func work(
        _ content: ImageContent, _ exporter: ImageExporter, _ saver: FileSaver, _ context: FileSaver.Context, saves: Bool, copies: Bool,
        previews: RecentFiles?
    ) async throws -> Work {
        let prepared = try exporter.prepare(content)
        let isPNG = exporter.settings.format == .png
        var work = Work()
        if copies || previews != nil || (saves && isPNG) { work.png = try await exporter.png(prepared) }
        if saves {
            let data = isPNG ? work.png! : try await exporter.file(prepared)
            work.saved = try saver.save(data, format: exporter.settings.format, context: context)
        }
        if let previews, let png = work.png {
            work.recent = try previews.store(png, name: saver.name(for: context))
            work.preview = prepared.preview(fitting: ThumbnailLayout.pixelLimit)
        }
        return work
    }

    @concurrent
    private nonisolated static func save(_ thumbnail: Thumbnail, _ saver: FileSaver, _ encoder: any ImageEncoding) async throws -> URL {
        let png = try Data(contentsOf: thumbnail.file, options: .mappedIfSafe), settings = thumbnail.settings
        let data = settings.format == .png ? png : try await encoder.convert(
            png, job: EncodeJob(format: settings.format, quality: settings.quality, pixelsPerPoint: 0, colorProfile: nil))
        return try saver.save(data, format: settings.format, context: thumbnail.context)
    }
}

/// The full-size images behind the thumbnails. They stay for a day: an app may still be reading a file dropped on it.
nonisolated struct RecentFiles: Sendable {
    var root = AppPaths.recent

    func store(_ png: Data, name: String) throws -> URL {
        removeOld()
        let folder = root.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let file = folder.appending(path: name).appendingPathExtension(ImageFormat.png.fileExtension)
        try png.write(to: file)
        return file
    }

    func removeOld(than age: TimeInterval = 86_400) {
        let manager = FileManager.default
        let folders = try? manager.contentsOfDirectory(at: root, includingPropertiesForKeys: [.creationDateKey])
        for folder in folders ?? [] {
            guard let created = try? folder.resourceValues(forKeys: [.creationDateKey]).creationDate, created.timeIntervalSinceNow < -age else { continue }
            try? manager.removeItem(at: folder)
        }
    }
}

/// What to tell the user when an image could not be finished.
enum SaveMessage {
    static func text(for error: any Error, folder: URL) -> String {
        let name = FileManager.default.displayName(atPath: folder.path)
        switch (error as? CocoaError)?.code {
        case .fileWriteOutOfSpace: return L("error.save.space", name)
        case .fileWriteNoPermission, .fileWriteVolumeReadOnly: return L("error.save.permission", name)
        case .some: return L("error.save.other", name)
        case nil: return L("error.capture")
        }
    }
}
