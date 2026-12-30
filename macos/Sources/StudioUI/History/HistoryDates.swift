import Foundation
import ScreenshotKit

/// Dates in the language of the app, with the region, the calendar and the clock that the Mac is set to.
nonisolated struct HistoryDates: Sendable {
    private let locale: Locale
    private let calendar: Calendar

    init(language: String = Localization.current, system: Locale = .current, calendar: Calendar = .current) {
        var parts = Locale.Components(locale: system)
        var words = Locale.Language.Components(identifier: language)
        words.region = system.region
        parts.languageComponents = words
        parts.hourCycle = system.hourCycle
        locale = Locale(components: parts)
        self.calendar = calendar
    }

    func startOfDay(for date: Date) -> Date { calendar.startOfDay(for: date) }

    /// Above the captures of a day: today, yesterday or the date, with the year only if it is another one.
    func title(of day: Date, now: Date = Date()) -> String {
        if calendar.isDate(day, inSameDayAs: now) { return L("history.today") }
        let before = calendar.date(byAdding: .day, value: -1, to: now)
        if let before, calendar.isDate(day, inSameDayAs: before) { return L("history.yesterday") }
        let date = style().month(.wide).day().weekday(.wide)
        return day.formatted(calendar.isDate(day, equalTo: now, toGranularity: .year) ? date : date.year())
    }

    func time(of date: Date) -> String { date.formatted(style(time: .shortened)) }
    func moment(of date: Date) -> String { date.formatted(style(date: .abbreviated, time: .shortened)) }

    /// What people type to find the captures of a day: its name, the weekday, the month, or the date in some form.
    func words(for day: Date, now: Date = Date()) -> String {
        let forms = [
            style().year().month(.wide).day().weekday(.wide), style().month(.abbreviated).day().weekday(.abbreviated),
            style(date: .numeric),
        ]
        let digits = Date.ISO8601FormatStyle(timeZone: calendar.timeZone).year().month().day()
        let names = [title(of: day, now: now), day.formatted(digits)] + forms.map { day.formatted($0) }
        return names.joined(separator: "\n")
    }

    private func style(
        date: Date.FormatStyle.DateStyle? = nil, time: Date.FormatStyle.TimeStyle? = nil
    ) -> Date.FormatStyle {
        Date.FormatStyle(date: date, time: time, locale: locale, calendar: calendar, timeZone: calendar.timeZone)
    }
}
