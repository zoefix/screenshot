using System.Globalization;
using Screenshot.Studio.Finding;
using Screenshot.Studio.History;
using Screenshot.Studio.Wording;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class FoldingTests
{
    [Theory]
    [InlineData("Microsoft Edge", "microsoft edge")]
    [InlineData("ＥＤＧＥ １２", "edge 12")]
    [InlineData("Café Ünïted", "cafe united")]
    [InlineData("ｴｸｾﾙ", "えくせる")]
    [InlineData("エディタ", "えでぃた")]
    [InlineData("歷史記錄", "歷史記錄")]
    [InlineData("", "")]
    public void What_only_looks_different_becomes_the_same(string text, string folded) =>
        Assert.Equal(Folding.Fold(folded), Folding.Fold(text));

    [Fact]
    public void Different_syllables_stay_different()
    {
        Assert.NotEqual(Folding.Fold("か"), Folding.Fold("が"));
        Assert.Equal(Folding.Fold("が"), Folding.Fold("ガ"));
        // Half of a character, which is no text at all.
        Assert.Equal("a\uD83D", Folding.Fold("A\uD83D"));
    }
}

public sealed class HistoryDatesTests
{
    private static readonly DateTimeOffset s_now = Entries.Date("2026-12-31T15:30");

    private static HistoryDates Dates(string language, bool has24Hours = true)
    {
        var texts = Texts.Load(language);
        return new HistoryDates(language, has24Hours, s_now, TimeZoneInfo.Utc, key => texts[key]);
    }

    [Theory]
    [InlineData(Languages.TraditionalChinese, "今天", "昨天", "12月25日 星期五", "2025年12月20日 星期六")]
    [InlineData(Languages.SimplifiedChinese, "今天", "昨天", "12月25日 星期五", "2025年12月20日 星期六")]
    [InlineData(Languages.English, "Today", "Yesterday", "Friday, December 25", "Saturday, December 20, 2025")]
    [InlineData(Languages.Japanese, "今日", "昨日", "12月25日 金曜日", "2025年12月20日 土曜日")]
    public void A_day_is_called_what_people_call_it(string language, string today, string yesterday, string thisYear, string another)
    {
        var dates = Dates(language);
        Assert.Equal(today, dates.Title(new DateOnly(2026, 12, 31)));
        Assert.Equal(yesterday, dates.Title(new DateOnly(2026, 12, 30)));
        Assert.Equal(thisYear, dates.Title(new DateOnly(2026, 12, 25)));
        Assert.Equal(another, dates.Title(new DateOnly(2025, 12, 20)));
    }

    [Theory]
    [InlineData(Languages.TraditionalChinese, "下午 3:26", "2026年12月31日 15:26")]
    [InlineData(Languages.SimplifiedChinese, "下午 3:26", "2026年12月31日 15:26")]
    [InlineData(Languages.English, "3:26 PM", "December 31, 2026, 15:26")]
    [InlineData(Languages.Japanese, "午後3:26", "2026年12月31日 15:26")]
    public void Times_follow_the_clock_of_Windows(string language, string time, string moment)
    {
        var date = Entries.Date("2026-12-31T15:26");
        Assert.Equal("15:26", Dates(language).Time(date));
        Assert.Equal(time, Dates(language, has24Hours: false).Time(date));
        Assert.Equal(moment, Dates(language).Moment(date));
    }

    [Fact]
    public void Knows_which_clock_that_is()
    {
        Assert.False(HistoryDates.Shows24Hours(CultureInfo.GetCultureInfo("en-US")));
        Assert.True(HistoryDates.Shows24Hours(CultureInfo.GetCultureInfo("de-DE")));
    }

    [Fact]
    public void A_day_begins_where_the_user_is()
    {
        var east = TimeZoneInfo.CreateCustomTimeZone("east", TimeSpan.FromHours(8), "east", "east");
        var dates = new HistoryDates(Languages.English, true, s_now, east, key => key);
        Assert.Equal(new DateOnly(2026, 12, 31), dates.DayOf(Entries.Date("2026-12-30T16:00")));
        Assert.Equal(new DateOnly(2026, 12, 30), dates.DayOf(Entries.Date("2026-12-30T15:59")));
        Assert.Equal(TimeSpan.FromMinutes(30), HistoryDates.UntilTomorrow(s_now, east));
        Assert.Equal(TimeSpan.FromHours(8.5), HistoryDates.UntilTomorrow(s_now, TimeZoneInfo.Utc));
    }
}

public sealed class HistorySearchTests
{
    private static readonly CaptureEntry[] s_entries =
    [
        Entries.Of(1, "2026-12-31T15:26", "Microsoft Edge") with { Text = "Getting started\nwith Aurora" },
        Entries.Of(2, "2026-12-31T09:12", kind: CaptureKind.Display),
        Entries.Of(3, "2026-12-30T16:22", "Microsoft Edge", CaptureKind.Long),
        Entries.Of(4, "2026-12-30T11:05", "Excel"),
        Entries.Of(5, "2026-12-25T16:12", "Excel", CaptureKind.Selection) with { Text = "予算 エクセル" },
    ];

    private static IReadOnlyList<HistoryDay> Find(HistoryFilter filter, string language = Languages.TraditionalChinese)
    {
        var texts = Texts.Load(language);
        var dates = new HistoryDates(language, true, Entries.Date("2026-12-31T15:30"), TimeZoneInfo.Utc, key => texts[key]);
        return new HistorySearch(dates, key => texts[key]).Days(s_entries, filter, CancellationToken.None)!;
    }

    private static IEnumerable<string> Ids(string query, string language = Languages.TraditionalChinese) =>
        Find(new HistoryFilter(query, null), language).SelectMany(day => day.Entries).Select(entry => entry.Id);

    [Fact]
    public void Captures_are_sorted_by_day()
    {
        var days = Find(HistoryFilter.None);
        Check.Same([new DateOnly(2026, 12, 31), new DateOnly(2026, 12, 30), new DateOnly(2026, 12, 25)], days.Select(day => day.Date));
        Check.Same([2, 2, 1], days.Select(day => day.Entries.Count));
        Check.Same(s_entries, days.SelectMany(day => day.Entries));
    }

    [Theory]
    [InlineData("edge", "1 3")]
    [InlineData("ＥＤＧＥ  長截圖", "3")]
    [InlineData("started", "1")]
    [InlineData("aurora microsoft", "1")]
    [InlineData("えくせる", "5")]
    [InlineData("整個螢幕", "2")]
    [InlineData("視窗", "1 4")]
    [InlineData("今天", "1 2")]
    [InlineData("昨天 excel", "4")]
    [InlineData("excel 昨天", "4")]
    [InlineData("週五", "5")]
    [InlineData("禮拜五", "5")]
    [InlineData("星期五", "5")]
    [InlineData("12/25", "5")]
    [InlineData("2026-12-25", "5")]
    [InlineData("12月30日", "3 4")]
    [InlineData("2026年", "1 2 3 4 5")]
    [InlineData("excel 今天", "")]
    [InlineData("xyz", "")]
    [InlineData("  ", "1 2 3 4 5")]
    public void Finds_what_people_type(string query, string numbers) =>
        Check.Same(numbers.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(number => Entries.Id(int.Parse(number))), Ids(query));

    [Theory]
    [InlineData("yesterday", "3 4")]
    [InlineData("december 25", "5")]
    [InlineData("25 december 2026", "5")]
    [InlineData("friday", "5")]
    [InlineData("window edge", "1")]
    public void Finds_it_in_other_languages_as_well(string query, string numbers) =>
        Check.Same(numbers.Split(' ').Select(number => Entries.Id(int.Parse(number))), Ids(query, Languages.English));

    [Fact]
    public void Shows_one_program_only()
    {
        var days = Find(new HistoryFilter("", "Excel"));
        Check.Same([Entries.Id(4), Entries.Id(5)], days.SelectMany(day => day.Entries).Select(entry => entry.Id));
        Check.Same([Entries.Id(5)], Find(new HistoryFilter("予算", "Excel")).SelectMany(day => day.Entries).Select(entry => entry.Id));
        Check.Same(["Excel", "Microsoft Edge"], HistorySearch.Apps(s_entries));
    }

    [Fact]
    public void Stops_when_nobody_waits_any_more()
    {
        var dates = new HistoryDates(Languages.English, true, Entries.Date("2026-12-31T15:30"), TimeZoneInfo.Utc, key => key);
        Assert.Null(new HistorySearch(dates, key => key).Days(s_entries, HistoryFilter.None, new CancellationToken(canceled: true)));
    }
}

public sealed class HistoryChangeTests
{
    private const string Id = "0A1B2C3D-0000-4000-8000-00000000000F";

    [Theory]
    [InlineData(@"C:\History\" + Id, true)]
    [InlineData(@"C:\History\" + Id + @"\entry.json", true)]
    [InlineData(@"c:\history\" + Id + @"\entry.json", true)]
    [InlineData(@"C:\History\.temporary-" + Id, false)]
    [InlineData(@"C:\History\.temporary-" + Id + @"\image.png", false)]
    [InlineData(@"C:\History\0a1b2c3d-0000-4000-8000-00000000000f", false)]
    [InlineData(@"C:\History\{0A1B2C3D-0000-4000-8000-00000000000F}", false)]
    [InlineData(@"C:\History", false)]
    [InlineData(@"C:\History\notes.txt", false)]
    [InlineData(@"D:\" + Id, false)]
    [InlineData(null, false)]
    public void Knows_which_capture_a_file_belongs_to(string? path, bool isOne) =>
        Assert.Equal(isOne ? Id : null, HistoryChange.IdIn(@"C:\History", path));
}
