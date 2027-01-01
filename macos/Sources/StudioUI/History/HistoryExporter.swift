import Export
import Foundation
import ScreenshotCore
import ScreenshotKit

/// Turns captures into finished images. The marks become part of them, so what is covered never leaves this Mac.
nonisolated struct HistoryExporter: Sendable {
    /// Twenty displays of a MacBook, or thirteen with 5K. More would need gigabytes of memory for a moment.
    private static let mostCombinedPixels: CGFloat = 200_000_000

    let store: CaptureStore

    @concurrent
    func png(_ entry: CaptureEntry, _ settings: ExportSettings) async throws -> Data {
        let (exporter, content) = try prepared(entry, settings)
        return try await exporter.png(content)
    }

    /// Writes the image into the folder of the user, in the format of the user.
    @concurrent
    func save(_ entry: CaptureEntry, _ settings: ExportSettings, _ saver: FileSaver) async throws -> URL {
        let (exporter, content) = try prepared(entry, settings), data = try await exporter.file(content)
        return try saver.save(data, format: settings.format, context: entry.context(content))
    }

    /// A PNG for another app, in a folder of its own that the system clears.
    @concurrent
    func share(_ entry: CaptureEntry, _ settings: ExportSettings, _ saver: FileSaver) async throws -> URL {
        let (exporter, content) = try prepared(entry, settings), png = try await exporter.png(content)
        try Task.checkCancellation()
        let manager = FileManager.default, privately: [FileAttributeKey: Any] = [.posixPermissions: 0o700]
        let folder = manager.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try manager.createDirectory(at: folder, withIntermediateDirectories: true, attributes: privately)
        let file = folder.appending(path: saver.name(for: entry.context(content))).appendingPathExtension("png")
        try png.write(to: file)
        return file
    }

    /// Makes a new capture out of several, in the order they were taken. Those stay as they are.
    @concurrent
    func combine(
        _ entries: [CaptureEntry], isVertical: Bool, style: OutputStyle, isTemporary: Bool, _ settings: ExportSettings
    ) async throws -> CaptureEntry {
        let entries = entries.sorted { $0.date < $1.date }
        guard try area(of: entries, isVertical: isVertical) <= Self.mostCombinedPixels
        else { throw HistoryFailure.tooLarge }
        var parts: [ImageContent] = []
        for entry in entries {
            let part = try StoredCapture(entry, in: store).finished(), region = part.region, picture = part.picture
            // What was cropped away need not wait for the others.
            parts.append(region.width == picture.width && region.height == picture.height ? part : try part.cut())
        }
        let content = try ImageContent.combined(parts, isVertical: isVertical)
        parts = []
        let profile = content.picture.colorSpace.copyICCData() as Data?
        let image = try content.read { pixels in
            try PixelCore.png(pixels, colorProfile: profile, pixelsPerPoint: content.scale)
        }
        let names = Set(entries.map(\.appName)), apps = entries.compactMap(\.apps)
        let result = CaptureEntry(
            kind: .selection, appName: names.count == 1 ? entries.first?.appName : nil,
            // If nobody knows for one of them, nobody knows for all of them together.
            apps: apps.count == entries.count ? Array(Set(apps.joined())).sorted() : nil, width: content.region.width,
            height: content.region.height, scale: content.scale, style: style, isTemporary: isTemporary)
        let preview = try? await ImageExporter(settings: settings, encoder: LocalEncoder()).preview(of: content)
        try store.add(result, image: image, marks: nil, preview: preview)
        return result
    }

    /// Pixels of the combined image, which is as sharp as the sharpest of the others.
    private func area(of entries: [CaptureEntry], isVertical: Bool) throws -> CGFloat {
        let sizes = try entries.map { try HistoryPicture.Plan($0, in: store, OutputLook()).content }
        let widths = sizes.map(\.width), heights = sizes.map(\.height)
        let width = isVertical ? widths.max() ?? 0 : widths.reduce(0, +)
        let height = isVertical ? heights.reduce(0, +) : heights.max() ?? 0
        let scale = CGFloat(entries.map(\.scale).max() ?? 1)
        return width * height * scale * scale
    }

    private func prepared(_ entry: CaptureEntry, _ settings: ExportSettings) throws -> (ImageExporter, ImageContent) {
        let exporter = ImageExporter(settings: settings, encoder: LocalEncoder())
        return (exporter, try exporter.prepare(StoredCapture(entry, in: store).finished()))
    }
}

private nonisolated extension CaptureEntry {
    func context(_ content: ImageContent) -> FileSaver.Context {
        let kind: FileSaver.Kind = switch self.kind {
        case .window: .window
        case .display: .display
        case .selection, .long, .imported: .selection
        }
        return FileSaver.Context(
            date: date, appName: appName, width: content.region.width, height: content.region.height, kind: kind)
    }
}
