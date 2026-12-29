import AppKit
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

    func deliver(_ selection: Selection, using loader: ContentLoader) {
        let settings = ExportSettings(preferences, style: selection.style)
        let saver = FileSaver(preferences)
        let copies = selection.action == .copy || preferences[Key.copyWhenSaving]
        let previews = preferences[Key.showThumbnail] ? recent : nil
        let exporter = ImageExporter(settings: settings, encoder: encoder)

        Task {
            do {
                let content = try await loader.load(selection)
                let context = FileSaver.Context(
                    date: Date(), appName: selection.appName, width: content.region.width, height: content.region.height,
                    kind: selection.window != nil ? .window : selection.displays.contains { $0.frame == selection.rect } ? .display : .selection)
                let result = try await Self.work(content, exporter, saver, context, saves: selection.action == .save, copies: copies, previews: previews)
                if let png = result.png, copies { copy(png) }
                if let preview = result.preview, let recent = result.recent {
                    thumbnails.add(Thumbnail(
                        image: preview, size: content.size, file: recent, savedFile: result.saved, context: context, settings: settings,
                        origin: selection.rect))
                }
                if !preferences[Key.onboardingDone] { preferences[Key.practiceCaptures] += 1 }
                onDelivered?(.success(result.saved))
            } catch CaptureError.noPermission {
                StudioLink.show(.onboarding)
                onDelivered?(.failure(CaptureError.noPermission))
            } catch {
                Log.output.error("Image was not finished: \(String(describing: error), privacy: .public)")
                Toast.show(SaveMessage.text(for: error, folder: saver.folder), symbol: "exclamationmark.triangle", seconds: 5)
                onDelivered?(.failure(error))
            }
        }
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
        copy(png)
    }

    private func copy(_ png: Data) {
        pasteboard.clearContents()
        pasteboard.setData(png, forType: .png)
    }

    private struct Work: Sendable {
        var png: Data?
        var saved: URL?
        var recent: URL?
        var preview: Picture?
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
