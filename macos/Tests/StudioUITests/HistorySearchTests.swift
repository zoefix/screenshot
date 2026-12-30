import CoreServices
import Foundation
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct HistorySearchTests {
    private let calendar: Calendar
    private let dates: HistoryDates
    /// Tuesday, half past three in the afternoon.
    private let now: Date

    init() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "Asia/Taipei"))
        self.calendar = calendar
        dates = HistoryDates(language: "en", system: Locale(identifier: "en_US"), calendar: calendar)
        let parts = DateComponents(calendar: calendar, year: 2026, month: 12, day: 29, hour: 15, minute: 30)
        now = try #require(parts.date)
    }

    private func entry(
        _ appName: String?, hoursAgo: Double, kind: CaptureEntry.Kind = .window, text: String? = nil
    ) -> CaptureEntry {
        CaptureEntry(
            date: now.addingTimeInterval(-3600 * hoursAgo), kind: kind, appName: appName, width: 10, height: 10,
            scale: 1, style: .plain, text: text)
    }

    /// The names of the apps, day by day.
    private func find(_ query: String, app: String? = nil, in entries: [CaptureEntry]) async -> [[String]] {
        let search = HistorySearch(filter: HistoryFilter(query: query, app: app), dates: dates, now: now)
        let days = await search.days(of: entries) ?? []
        return days.map { day in day.entries.map { $0.appName ?? "" } }
    }

    @Test func daysBeginAtMidnight() async throws {
        let entries = [
            entry("a", hoursAgo: 1), entry("b", hoursAgo: 15), entry("c", hoursAgo: 16), entry("d", hoursAgo: 40),
        ]
        let days = try #require(await HistorySearch(filter: HistoryFilter(), dates: dates, now: now).days(of: entries))
        let names = days.map { day in day.entries.map { $0.appName ?? "" } }
        #expect(names == [["a", "b"], ["c"], ["d"]])
        #expect(days.map(\.date) == days.map(\.date).sorted(by: >))
        #expect(days[0].date == calendar.startOfDay(for: now))
    }

    @Test func everyWordHasToMatchSomething() async {
        let entries = [
            entry("Safari", hoursAgo: 1, text: "Flight to Taipei\nGate 7"), entry("Safari", hoursAgo: 2),
            entry("Notes", hoursAgo: 3, text: "Café in Taipei"),
        ]
        #expect(await find("", in: entries) == [["Safari", "Safari", "Notes"]])
        #expect(await find("safari", in: entries) == [["Safari", "Safari"]])
        #expect(await find("SAFARI  taipei", in: entries) == [["Safari"]])
        #expect(await find("cafe", in: entries) == [["Notes"]])
        #expect(await find("safari cafe", in: entries).isEmpty)
    }

    @Test func onlyOneAppIfWanted() async {
        let entries = [entry("Safari", hoursAgo: 1), entry(nil, hoursAgo: 2), entry("Notes", hoursAgo: 30)]
        #expect(await find("", app: "Notes", in: entries) == [["Notes"]])
        #expect(await find("safari", app: "Notes", in: entries).isEmpty)
        #expect(HistorySearch.apps(in: entries + entries) == ["Notes", "Safari"])
    }

    @Test func daysHaveNames() async {
        let entries = [entry("today", hoursAgo: 1), entry("before", hoursAgo: 24), entry("older", hoursAgo: 24 * 40)]
        #expect(await find("december", in: entries) == [["today"], ["before"]])
        #expect(await find("tuesday", in: entries) == [["today"]])
        #expect(await find("mon", in: entries) == [["before"]])
        #expect(await find("2026-11-19", in: entries) == [["older"]])
        #expect(await find("12/28/2026 before", in: entries) == [["before"]])
    }

    @Test func titlesNameTheYearOnlyIfItIsAnotherOne() {
        let today = calendar.startOfDay(for: now)
        #expect(dates.title(of: today, now: now) == "history.today")
        #expect(dates.title(of: today.addingTimeInterval(-86_400), now: now) == "history.yesterday")
        #expect(dates.title(of: today.addingTimeInterval(-86_400 * 2), now: now) == "Sunday, December 27")
        #expect(dates.title(of: today.addingTimeInterval(-86_400 * 365), now: now) == "Monday, December 29, 2025")
    }

    @Test func theClockIsThatOfTheMac() {
        let german = HistoryDates(language: "en", system: Locale(identifier: "de_DE"), calendar: calendar)
        #expect(german.time(of: now) == "15:30")
        #expect(dates.time(of: now).hasPrefix("3:30"))
    }

    @Test func givesUpWhenNobodyWaits() async {
        let entries = (0..<1000).map { entry("Safari", hoursAgo: Double($0)) }
        let search = HistorySearch(filter: HistoryFilter(query: "x"), dates: dates, now: now)
        let task = Task { await search.days(of: entries) }
        task.cancel()
        #expect(await task.value == nil)
    }

    @Test func knowsWhichCapturesHaveChanged() {
        let id = UUID().uuidString, other = UUID().uuidString, root = "/private/var/Captures/"
        let paths = [root + id, root + id + "/entry.json", root + ".temporary-" + UUID().uuidString, root + other + "/"]
        #expect(HistoryChange(paths: paths, flags: [0, 0, 0, 0]) == .captures([id, other]))
        let lost = FSEventStreamEventFlags(kFSEventStreamEventFlagMustScanSubDirs)
        #expect(HistoryChange(paths: [root], flags: [lost]) == .everything)
    }
}
