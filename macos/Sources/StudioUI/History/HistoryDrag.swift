import AppKit
import Export
import ScreenshotKit
import Synchronization

/// Finished images on their way into another app. They have to be files before the drag begins, because hardly any app
/// takes the promise of one.
final class HistoryDrag {
    /// At the same time. Each may be as large as a display.
    private nonisolated static let crew = 2
    private static let patience: TimeInterval = 10

    private let store: CaptureStore
    private let preferences: Preferences
    private var shelf = Shelf()
    private var orders: Set<String> = []
    private var work: Task<Void, Never>?

    init(store: CaptureStore, preferences: Preferences) {
        self.store = store
        self.preferences = preferences
    }

    /// What is dragged over the window is its own.
    var isUnderway: Bool { !orders.isEmpty }

    /// Waits for the file, as the system wants it at once. Nil when there will be none. The others are those that are
    /// dragged along, so they are made at the same time.
    func file(for entry: CaptureEntry, among others: [CaptureEntry]) -> URL? {
        if !orders.contains(entry.id) { prepare(others.contains { $0.id == entry.id } ? others : [entry]) }
        let end = Date(timeIntervalSinceNow: Self.patience)
        // Not by blocking the thread: the picture on the desktop, which may be the backdrop, is looked up on it.
        while !shelf.isDone(entry.id), Date() < end {
            RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
        }
        return shelf.file(for: entry.id)
    }

    /// Nobody has taken the files, so nobody needs them.
    func cancel() {
        for file in shelf.close() { Self.remove(file) }
        letGo()
    }

    /// Another app has the files now, or will read them in a moment. The system clears them later.
    func letGo() {
        work?.cancel()
        work = nil
        shelf = Shelf()
        orders = []
    }

    private func prepare(_ entries: [CaptureEntry]) {
        cancel()
        let exporter = HistoryExporter(store: store), saver = FileSaver(preferences), shelf = shelf
        let orders = entries.map { entry in (entry: entry, settings: ExportSettings(preferences, style: entry.style)) }
        self.orders = Set(entries.map(\.id))
        work = Task.detached(priority: .userInitiated) {
            await withTaskGroup(of: Void.self) { group in
                for (index, order) in orders.enumerated() {
                    if index >= Self.crew { _ = await group.next() }
                    group.addTask {
                        let file = try? await exporter.share(order.entry, order.settings, saver)
                        if !shelf.put(file, for: order.entry.id), let file { Self.remove(file) }
                    }
                }
            }
        }
    }

    private nonisolated static func remove(_ file: URL) {
        try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
    }
}

/// Where the files are put down as soon as they are ready, by whatever thread.
private nonisolated final class Shelf: Sendable {
    private struct State {
        var files: [String: URL] = [:]
        var done: Set<String> = []
        var isClosed = false
    }

    private let state = Mutex(State())

    /// Without a file it was not possible. False when nobody waits for it any more.
    func put(_ file: URL?, for id: String) -> Bool {
        state.withLock { state in
            guard !state.isClosed else { return false }
            state.files[id] = file
            state.done.insert(id)
            return true
        }
    }

    func isDone(_ id: String) -> Bool { state.withLock { $0.done.contains(id) } }
    func file(for id: String) -> URL? { state.withLock { $0.files[id] } }

    /// Takes no more, and gives back what is there.
    func close() -> [URL] {
        state.withLock { state in
            state.isClosed = true
            defer { state.files = [:] }
            return Array(state.files.values)
        }
    }
}
