import Foundation
import Observation
import ScreenshotKit

/// The captures on this Mac as the window shows them: those the user is looking for, sorted by day, and up to date with
/// whatever the app, the editor or a cleaning does to them.
@Observable
final class HistoryModel {
    /// Nil until the captures were read for the first time.
    private(set) var days: [HistoryDay]?
    /// Every app there is a capture of.
    private(set) var apps: [String] = []
    /// Of all captures, whether they are shown or not.
    private(set) var count = 0
    private(set) var selection: Set<String> = []
    /// The capture that is shown large.
    let viewer: HistoryViewer
    /// Goes up when pictures have changed under the same identifiers, and with every new day.
    private(set) var revision = 0

    /// What happens to the captures and what came of it. Only for the actions.
    var notice: HistoryNotice?
    var failure: HistoryFailure?
    var progress: HistoryProgress?
    /// Captures that go as soon as the user agrees.
    var doomed: [CaptureEntry]?

    private var wanted = HistoryFilter()

    @ObservationIgnored let studio: Studio
    @ObservationIgnored let drag: HistoryDrag
    /// Gives the keyboard to the grid.
    @ObservationIgnored var enterGrid: () -> Void = {}
    /// They wait for each other, because each may take up as much memory as several displays.
    @ObservationIgnored var actions: [Task<Void, Never>] = []
    @ObservationIgnored private var entries: [CaptureEntry] = []
    @ObservationIgnored private var versions: [String: Int] = [:]
    @ObservationIgnored private var watcher: HistoryWatcher?
    @ObservationIgnored private var search: Task<Void, Never>?
    @ObservationIgnored private var newDay: (any NSObjectProtocol)?

    init(_ studio: Studio) {
        self.studio = studio
        viewer = HistoryViewer(store: studio.captures, preferences: studio.preferences, reader: studio.reader)
        drag = HistoryDrag(store: studio.captures, preferences: studio.preferences.store)
        newDay = NotificationCenter.default.addObserver(
            forName: .NSCalendarDayChanged, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.dayChanged() }
        }
    }

    isolated deinit {
        if let newDay { NotificationCenter.default.removeObserver(newDay) }
    }

    var store: CaptureStore { studio.captures }

    // MARK: Keeping up

    /// Reads all captures and follows what happens to them until the task is cancelled.
    func follow() async {
        let watcher = HistoryWatcher(store.root)
        self.watcher = watcher
        defer { self.watcher = nil }
        await take(.everything)
        for await change in watcher.changes { await take(change) }
    }

    func take(_ change: HistoryChange) async {
        let changed: Set<String>
        switch change {
        case .everything:
            entries = await Self.read(nil, store)
            changed = Set(entries.map(\.id))
        case .captures(let ids):
            let found = await Self.read(ids, store)
            entries.removeAll { ids.contains($0.id) }
            entries.append(contentsOf: found)
            // Like the store does it.
            entries.sort { $0.date == $1.date ? $0.id < $1.id : $0.date > $1.date }
            changed = ids
        }
        for id in changed { versions[id, default: 0] += 1 }
        revision += 1
        count = entries.count
        apps = HistorySearch.apps(in: entries)
        if let app = wanted.app, !apps.contains(app) { wanted.app = nil }
        if let shown = viewer.entry, changed.contains(shown.id) {
            viewer.show(entries.first { $0.id == shown.id }, version: version(of: shown.id))
        }
        await arrange().value
    }

    /// The captures with these identifiers or, without any, all of them. Those nobody wants to keep are left out.
    @concurrent
    private nonisolated static func read(_ ids: Set<String>?, _ store: CaptureStore) async -> [CaptureEntry] {
        (ids?.compactMap(store.entry) ?? store.entries()).filter { !$0.isTemporary }
    }

    /// Another version stands for other pixels under the same identifier.
    func version(of id: String) -> Int { versions[id] ?? 0 }

    private func dayChanged() {
        revision += 1
        arrange()
    }

    // MARK: Looking for something

    var filter: HistoryFilter {
        get { wanted }
        set {
            guard newValue != wanted else { return }
            wanted = newValue
            arrange()
        }
    }

    @discardableResult
    private func arrange() -> Task<Void, Never> {
        search?.cancel()
        let finder = HistorySearch(filter: wanted), all = entries
        let task = Task {
            guard let found = await finder.days(of: all), !Task.isCancelled else { return }
            days = found
            // What cannot be seen must not be deleted by accident.
            let visible = selection.intersection(shown.map(\.id))
            if visible.count < selection.count { selection = visible }
        }
        search = task
        return task
    }

    // MARK: Selecting

    /// All captures that are shown, the newest first.
    var shown: [CaptureEntry] { (days ?? []).flatMap(\.entries) }

    var selected: [CaptureEntry] { selection.isEmpty ? [] : shown.filter { selection.contains($0.id) } }

    func select(_ ids: Set<String>) {
        if ids != selection { selection = ids }
    }

    /// Shows the first selected capture large.
    func view() {
        guard let entry = selected.first else { return }
        viewer.show(entry, version: version(of: entry.id))
    }

    func endViewing() { viewer.show(nil) }

    /// Goes on to another capture while one is shown large: to a selected one if there are several, or to any other.
    /// False when there is none in that direction.
    @discardableResult
    func step(_ distance: Int) -> Bool {
        guard let current = viewer.entry else { return false }
        let hasSeveral = selection.count > 1 && selection.contains(current.id), choices = hasSeveral ? selected : shown
        guard let place = choices.firstIndex(where: { $0.id == current.id }), choices.indices.contains(place + distance)
        else { return false }
        let next = choices[place + distance]
        if !hasSeveral { selection = [next.id] }
        viewer.show(next, version: version(of: next.id))
        return true
    }

    /// Takes captures out of the window that are gone. What takes their place is selected.
    func forget(_ ids: Set<String>) async {
        let all = shown, last = all.lastIndex { ids.contains($0.id) } ?? 0
        let next = all[last...].first { !ids.contains($0.id) } ?? all[..<last].last { !ids.contains($0.id) }
        let wasViewing = viewer.entry.map { ids.contains($0.id) } ?? false
        await take(.captures(ids))
        selection = next.map { [$0.id] } ?? []
        if wasViewing { viewer.show(next, version: next.map { version(of: $0.id) } ?? 0) }
    }
}
