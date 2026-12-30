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
    /// Keeps a capture for later and returns its identifier. Not set for images that are kept already.
    var onCapture: ((CapturedContent, Order) -> String?)?
    /// The same for a long capture, which is a PNG already.
    var onLongCapture: ((Data, Bitmap?, _ scale: CGFloat, Order) -> String?)?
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
        var kind = CaptureEntry.Kind.selection
        var appName: String?
        var bundleID: String?
        /// The bundle identifiers of all apps in it.
        var apps: [String] = []
        /// Desktop points: the thumbnail flies from here to its corner.
        var place: CGRect
    }

    func deliver(_ selection: Selection, using loader: ContentLoader) {
        let isDisplay = selection.displays.contains { $0.frame == selection.rect }
        let order = Order(
            style: selection.style, saves: selection.action == .save, copies: selection.action == .copy || preferences[Key.copyWhenSaving],
            kind: selection.window != nil ? .window : isDisplay ? .display : .selection, appName: selection.appName,
            bundleID: selection.bundleID, apps: selection.apps, place: selection.rect)
        // Several areas are several images, in the order they were drawn, but one copy.
        let areas = selection.others.map(selection.alone) + [selection], withLight = preferences[Key.imageFormat].holdsLight
        deliver(order, isNew: true, areas.map { area in Part(place: area.rect) { try await loader.load(area, withLight: withLight) } })
    }

    /// An image that is on screen or in the history already.
    func deliver(_ order: Order, _ load: @escaping @Sendable () async throws -> ImageContent) {
        deliver(order, isNew: false, [Part(place: order.place) { CapturedContent(original: try await load()) }])
    }

    /// One image of an order.
    private struct Part: Sendable {
        let place: CGRect
        let load: @Sendable () async throws -> CapturedContent
    }

    private func deliver(_ order: Order, isNew: Bool, _ parts: [Part]) {
        let settings = ExportSettings(preferences, style: order.style), saver = FileSaver(preferences)
        let previews = preferences[Key.showThumbnail] ? recent : nil
        let exporter = ImageExporter(settings: settings, encoder: encoder)
        Task {
            do {
                var copied: [Data] = [], saved: URL?
                for part in parts {
                    let content = try await part.load(), size = content.original.size, region = content.original.region
                    let context = FileSaver.Context(
                        date: Date(), appName: order.appName, width: region.width, height: region.height, kind: order.kind.fileKind)
                    let result = try await Self.work(
                        content, exporter, saver, context, saves: order.saves, copies: order.copies, previews: previews)
                    if order.copies, let png = result.png { copied.append(png) }
                    saved = result.saved ?? saved
                    let capture = isNew ? onCapture?(content, order) : nil
                    show(result, size: size, context, settings, from: part.place, capture: capture)
                }
                if !copied.isEmpty { copy(copied) }
                // Without a thumbnail nothing else tells that it is done.
                if previews == nil { Announcement.say(L(saved != nil ? "thumbnail.saved" : "thumbnail.copied")) }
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
        if let own = settings.look.backdrop, own.isPicture {
            let size = (width: Int(display.frame.width * display.scale), height: Int(display.frame.height * display.scale))
            backdrop = await Wallpaper.picture(for: own, on: display.id, covering: size, colorSpace: settings.colorSpace(of: display.id))
        }
        let limit = ThumbnailLayout.pixelLimit
        let preview = await client.preview(size: CGSize(width: limit.width, height: limit.width * 8))
        // The pixels alone first: they are what the history keeps and the editor works with.
        var plain = export
        plain.look = ExportLook(OutputLook(), contentSize: area.size)
        plain.isReduced = false
        plain.file.pixelsPerPoint = display.scale
        let original = try await client.finish(plain, backdrop: nil), png = try await client.finish(export, backdrop: backdrop)
        copy([png])
        let order = Order(
            style: selection.style, kind: .long, appName: selection.appName, bundleID: selection.bundleID, apps: selection.apps, place: area)
        let capture = onLongCapture?(original, preview, display.scale, order)
        guard preferences[Key.showThumbnail], let preview else { return Announcement.say(L("thumbnail.copied")) }
        let factor = area.width / max(preview.size.width, 1)
        let size = CGSize(width: preview.size.width * factor, height: preview.size.height * factor)
        let context = FileSaver.Context(
            date: Date(), appName: selection.appName, width: Int(size.width * display.scale), height: Int(size.height * display.scale),
            kind: .selection)
        let name = FileSaver(preferences).name(for: context), recent = recent
        let file = try await Task.detached { try recent.store(png, name: name) }.value
        show(Work(saved: nil, recent: file, preview: preview), size: size, context, settings, from: area, capture: capture)
    }

    private func show(
        _ work: Work, size: CGSize, _ context: FileSaver.Context, _ settings: ExportSettings, from place: CGRect, capture: String?
    ) {
        guard let preview = work.preview, let file = work.recent else { return }
        thumbnails.add(Thumbnail(
            image: preview, size: size, file: file, brightFile: work.bright, savedFile: work.saved, context: context, settings: settings,
            origin: place, capture: capture))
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
        if thumbnail.movieSeconds != nil {
            pasteboard.clearContents()
            pasteboard.writeObjects([thumbnail.file as NSURL])
            return
        }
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
        var bright: URL?
        var preview: Bitmap?
    }

    @concurrent
    private nonisolated static func work(
        _ content: CapturedContent, _ exporter: ImageExporter, _ saver: FileSaver, _ context: FileSaver.Context, saves: Bool, copies: Bool,
        previews: RecentFiles?
    ) async throws -> Work {
        let prepared = try exporter.prepare(content.finished()), format = exporter.settings.format
        // What is brighter than white is not in the PNG, so the file for whoever saves it later has to be made now.
        let isBright = previews != nil && prepared.light != nil && format.holdsLight
        var work = Work()
        if copies || previews != nil || (saves && format == .png) { work.png = try await exporter.png(prepared) }
        let file = format == .png ? work.png : saves || isBright ? try await exporter.file(prepared) : nil
        if saves, let file { work.saved = try saver.save(file, format: format, context: context) }
        if let previews, let png = work.png {
            let recent = try previews.store(png, name: saver.name(for: context))
            work.recent = recent
            if isBright, let file { work.bright = try previews.store(file, format, beside: recent) }
            work.preview = prepared.preview(fitting: ThumbnailLayout.pixelLimit)
        }
        return work
    }

    @concurrent
    private nonisolated static func save(_ thumbnail: Thumbnail, _ saver: FileSaver, _ encoder: any ImageEncoding) async throws -> URL {
        let settings = thumbnail.settings
        // The system may have removed it in the meantime, and then the image without it is better than nothing.
        if let file = thumbnail.brightFile, let bright = try? Data(contentsOf: file, options: .mappedIfSafe) {
            return try saver.save(bright, format: settings.format, context: thumbnail.context)
        }
        let png = try Data(contentsOf: thumbnail.file, options: .mappedIfSafe)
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

    /// The same image as another file.
    func store(_ data: Data, _ format: ImageFormat, beside file: URL) throws -> URL {
        let place = file.deletingPathExtension().appendingPathExtension(format.fileExtension)
        try data.write(to: place)
        return place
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

extension CaptureEntry.Kind {
    /// What the system calls it in the marks of a file.
    nonisolated var fileKind: FileSaver.Kind {
        switch self {
        case .window: .window
        case .display: .display
        case .selection, .long, .imported: .selection
        }
    }
}
