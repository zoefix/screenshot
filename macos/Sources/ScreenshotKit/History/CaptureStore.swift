import Foundation
import ScreenshotCore

/// The captures on this Mac, a folder for each. The rules about them are those of the shared core. The app and Studio
/// work with the same captures at the same time, and so does any number of threads.
public struct CaptureStore: Sendable {
    public let root: URL
    private let history: History

    public init(root: URL = AppPaths.captures) {
        self.root = root
        history = History(root: root.path(percentEncoded: false))
    }

    // MARK: Looking

    /// The newest first. Whatever is broken or comes from somewhere else is left out.
    public func entries() -> [CaptureEntry] { history.entries().compactMap { CaptureEntry($0) } }

    /// The last ones without those that are temporary, the newest first. Fast enough for a menu.
    public func recent(_ count: Int) -> [CaptureEntry] {
        history.recent(count: UInt32(clamping: count)).compactMap { CaptureEntry($0) }
    }

    public func entry(_ id: String) -> CaptureEntry? { history.entry(id: id).flatMap { CaptureEntry($0) } }

    /// The pixels as they were captured. When there is no such capture, there is nothing at this place either.
    public func image(of id: String) -> URL {
        history.image(id: id).map { URL(filePath: $0) } ?? root.appending(path: "missing.png")
    }

    /// The finished image in small.
    public func preview(of id: String) -> URL? { history.preview(id: id).map { URL(filePath: $0) } }

    public func marks(of id: String) -> String? { history.marks(id: id) }

    /// Bytes on disk.
    public var size: Int { Int(clamping: history.size()) }

    // MARK: Changing

    /// Keeps a new capture, or nothing of it. `image` is a PNG, `preview` a PNG or a JPEG.
    public func add(_ entry: CaptureEntry, image: Data, marks: String?, preview: Data?) throws {
        try history.add(entry: HistoryEntry(entry), image: image, marks: marks, preview: preview ?? Data())
    }

    /// Without marks the old ones go, but without a preview the old one stays. A text that was recognized after the
    /// entry was read stays as well.
    public func update(_ entry: CaptureEntry, marks: String?, preview: Data?) throws {
        try history.update(entry: HistoryEntry(entry), marks: marks, preview: preview ?? Data())
    }

    /// Adds what was recognized in the image, and leaves everything else as it is.
    public func addText(_ text: String, to id: String) throws { try history.setText(id: id, text: text) }

    /// It is fine if some of them are gone already.
    public func remove(_ ids: [String]) throws { try history.remove(ids: ids) }

    public func removeAll() throws { try history.removeAll() }

    /// The captures that `clean` would remove now, except for temporary ones.
    public func outdated(olderThanDays days: Int, largerThanGigabytes gigabytes: Int) -> [String] {
        history.outdated(days: UInt32(clamping: days), gigabytes: UInt32(clamping: gigabytes))
    }

    /// Removes captures that are too old, then the oldest ones until the others fit, and temporary ones after a day.
    /// 0 means that there is no limit. The newest capture is never removed for its size. Returns how many went.
    @discardableResult
    public func clean(olderThanDays days: Int, largerThanGigabytes gigabytes: Int) -> Int {
        Int(history.clean(days: UInt32(clamping: days), gigabytes: UInt32(clamping: gigabytes)))
    }
}

private extension CaptureEntry {
    /// Nil for something that only a newer version of the app knows.
    init?(_ entry: HistoryEntry) {
        guard let kind = Kind(rawValue: entry.kind), let style = OutputStyle(rawValue: entry.style) else { return nil }
        self.init(
            id: entry.id, date: entry.date, kind: kind, appName: entry.appName, apps: entry.apps, width: Int(entry.width),
            height: Int(entry.height), scale: entry.scale, isShaped: entry.isShaped, style: style, hasMarks: entry.hasMarks,
            text: entry.text, isTemporary: entry.isTemporary)
    }
}

private extension HistoryEntry {
    init(_ entry: CaptureEntry) {
        self.init(
            id: entry.id, date: entry.date, kind: entry.kind.rawValue, appName: entry.appName, apps: entry.apps,
            width: UInt32(clamping: entry.width), height: UInt32(clamping: entry.height), scale: entry.scale,
            isShaped: entry.isShaped, style: entry.style.rawValue, hasMarks: entry.hasMarks, text: entry.text,
            isTemporary: entry.isTemporary)
    }
}
