import Export
import Foundation
import ScreenshotCore
import ScreenshotKit

/// Keeps captures on this Mac, so that they can be found, copied and changed later. Nothing of them stays in memory.
final class HistoryKeeper {
    private let preferences: Preferences
    private let store: CaptureStore
    private let reader: HistoryReader
    /// Captures on their way to the disk.
    private var writing: [String: Task<CaptureEntry?, Never>] = [:]
    private var lastWrite: Task<CaptureEntry?, Never>?
    /// Captures that nobody wants to keep. Each is there for as long as its thumbnail.
    private var passing: Set<String> = []
    private var newDay: (any NSObjectProtocol)?

    convenience init(preferences: Preferences, store: CaptureStore, reader: any TextReading) {
        self.init(preferences: preferences, store: store, reader: HistoryReader(store: store, reader: reader))
    }

    init(preferences: Preferences, store: CaptureStore, reader: HistoryReader) {
        self.preferences = preferences
        self.store = store
        self.reader = reader
    }

    isolated deinit {
        if let newDay { NotificationCenter.default.removeObserver(newDay) }
    }

    // MARK: Keeping

    /// `marks` are in desktop points. Returns at once, and the capture is there a moment later.
    func keep(
        _ content: ImageContent, marks: MarkDocument?, style: OutputStyle, kind: CaptureEntry.Kind, appName: String?,
        bundleID: String?
    ) -> String {
        let content = alone(content), origin = content.origin, size = content.size
        var placed: MarkDocument?
        if let marks, !marks.isEmpty() {
            placed = marks.placed(dx: -origin.x, dy: -origin.y, width: size.width, height: size.height)
        }
        let entry = CaptureEntry(
            kind: kind, appName: appName, width: content.region.width, height: content.region.height,
            scale: content.scale, isShaped: content.isShaped, style: style, hasMarks: placed != nil,
            isTemporary: isUnwanted(kind, bundleID))
        let writer = HistoryWriter(store: store, preferences: preferences, style: style)
        write(entry) { [placed] in try await writer.write(entry, content, marks: placed) }
        return entry.id
    }

    /// The same for a long image, which is a PNG already. `preview` is all of it in small.
    func keep(
        longCapture png: Data, preview: Bitmap?, scale: CGFloat, style: OutputStyle, appName: String?, bundleID: String?
    ) -> String {
        guard let size = HistoryWriter.size(ofPNG: png) else {
            Log.app.error("Long capture was not kept: this is no PNG")
            return UUID().uuidString
        }
        let entry = CaptureEntry(
            kind: .long, appName: appName, width: size.width, height: size.height, scale: scale, style: style,
            isTemporary: isUnwanted(.long, bundleID))
        let writer = HistoryWriter(store: store, preferences: preferences, style: style)
        write(entry) { try await writer.write(entry, longCapture: png, preview: preview) }
        return entry.id
    }

    /// Only the part that was captured: the picture around it may be a whole display.
    private func alone(_ content: ImageContent) -> ImageContent {
        let picture = content.picture, region = content.region
        guard region.width != picture.width || region.height != picture.height else { return content }
        return (try? content.cut()) ?? content
    }

    /// The user wants no history, or nothing of this app in it. Images from elsewhere belong to no app.
    private func isUnwanted(_ kind: CaptureEntry.Kind, _ bundleID: String?) -> Bool {
        guard preferences[Key.keepsHistory] else { return true }
        return kind != .imported && ExcludedApps(preferences[Key.historyExcludedApps]).contains(bundleID)
    }

    private func write(_ entry: CaptureEntry, _ work: @escaping @Sendable () async throws -> Void) {
        let last = lastWrite
        let task = Task.detached(priority: .utility) { () -> CaptureEntry? in
            // One after the other, because each needs room for its picture a few times.
            _ = await last?.value
            do {
                try await work()
                return entry
            } catch {
                Log.app.error("Capture was not kept: \(String(describing: error), privacy: .public)")
                return nil
            }
        }
        lastWrite = task
        writing[entry.id] = task
        if entry.isTemporary { passing.insert(entry.id) }
        let isRead = !entry.isTemporary && preferences[Key.historyReadsText]
        Task {
            let isKept = await task.value != nil
            writing[entry.id] = nil
            if isKept, isRead { reader.read(entry.id) }
        }
    }

    // MARK: Using

    /// Waits until the capture is on the disk. Nil when it did not get there.
    func stored(_ id: String) async -> CaptureEntry? {
        if let task = writing[id] { return await task.value }
        return store.entry(id)
    }

    /// The thumbnail of the capture is gone, and with it a capture that nobody wants to keep.
    func forget(_ id: String) {
        guard passing.remove(id) != nil else { return }
        let task = writing.removeValue(forKey: id), store = store
        Task.detached(priority: .utility) {
            _ = await task?.value
            try? store.remove([id])
        }
    }

    /// Shows the capture in the editor. From then on only cleaning removes it.
    func open(_ id: String) async {
        passing.remove(id)
        guard await stored(id) != nil else {
            return Toast.show(L("history.open.failed"), symbol: "exclamationmark.triangle", seconds: 5)
        }
        StudioLink.show(.editor(id))
    }

    /// The last captures that are meant to stay, the newest first.
    func recent(_ count: Int) -> [CaptureEntry] { store.recent(count) }

    /// Removes what is older or larger than the user wants, now and on every new day.
    func clean() {
        if newDay == nil {
            newDay = NotificationCenter.default.addObserver(
                forName: .NSCalendarDayChanged, object: nil, queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated { self?.clean() }
            }
        }
        let store = store, days = preferences[Key.historyDays], gigabytes = preferences[Key.historyGigabytes]
        Task.detached(priority: .utility) {
            let count = store.clean(olderThanDays: days, largerThanGigabytes: gigabytes)
            if count > 0 { Log.app.info("Removed \(count) captures from the history") }
        }
    }
}
