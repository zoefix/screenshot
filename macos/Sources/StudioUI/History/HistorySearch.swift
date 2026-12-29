import Foundation
import ScreenshotKit

/// The captures of one day, the newest first.
nonisolated struct HistoryDay: Equatable, Sendable {
    /// Its beginning.
    let date: Date
    var entries: [CaptureEntry]
}

/// What the user wants to see of the history.
nonisolated struct HistoryFilter: Equatable, Sendable {
    /// Words that all have to appear in the name of the app, in the image, in the date or in the kind of capture.
    var query = ""
    /// Nil stands for all apps.
    var app: String?

    var words: [Substring] { query.split(whereSeparator: \.isWhitespace) }
    var isEmpty: Bool { words.isEmpty && app == nil }
}

/// Finds captures and sorts them by day.
nonisolated struct HistorySearch: Sendable {
    let filter: HistoryFilter
    var dates = HistoryDates()
    var now = Date()

    /// Takes the captures from the newest to the oldest. Nil when somebody has cancelled the task.
    @concurrent
    func days(of entries: [CaptureEntry]) async -> [HistoryDay]? {
        let words = filter.words
        var days: [HistoryDay] = [], current: Date?
        // The words that the date of the current day does not answer.
        var rest: [Substring] = []
        for (index, entry) in entries.enumerated() {
            if index.isMultiple(of: 100), Task.isCancelled { return nil }
            guard filter.app == nil || entry.appName == filter.app else { continue }
            let day = dates.startOfDay(for: entry.date)
            if day != current {
                current = day
                let names = words.isEmpty ? "" : dates.words(for: day, now: now)
                rest = words.filter { !names.localizedStandardContains($0) }
            }
            guard rest.allSatisfy({ Self.matches(entry, $0) }) else { continue }
            if days.last?.date == day {
                days[days.count - 1].entries.append(entry)
            } else {
                days.append(HistoryDay(date: day, entries: [entry]))
            }
        }
        return days
    }

    private static func matches(_ entry: CaptureEntry, _ word: Substring) -> Bool {
        entry.name.localizedStandardContains(word) || entry.kindName.localizedStandardContains(word)
            || entry.text?.localizedStandardContains(word) == true
    }

    /// The names of all apps there are captures of.
    static func apps(in entries: [CaptureEntry]) -> [String] {
        Set(entries.compactMap(\.appName)).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }
}

nonisolated extension CaptureEntry {
    /// What the capture is called: the app it shows, or how it was taken if there is none.
    var name: String { appName ?? kindName }
    var kindName: String { L("history.kind.\(kind.rawValue)") }
}
