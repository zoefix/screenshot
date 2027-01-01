using System.Globalization;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.History;

/// <summary>Dates of captures in the language of the app, with the clock that Windows is set to.</summary>
/// <param name="language">One of <see cref="Languages.All"/>.</param>
/// <param name="now">What counts as today. Every new day needs a new one of these.</param>
/// <param name="text">The text for a key.</param>
public sealed class HistoryDates(string language, bool has24Hours, DateTimeOffset now, TimeZoneInfo zone, Func<string, string> text)
{
    private static readonly string[] s_shortDays = ["日", "一", "二", "三", "四", "五", "六"];

    private readonly CultureInfo _culture = Languages.Culture(language);

    public DateOnly Today { get; } = DateOnly.FromDateTime(TimeZoneInfo.ConvertTime(now, zone).DateTime);

    private bool IsEnglish => language == Languages.English;

    /// <summary>Whether a clock shows 15 hours, as the format of Windows says, such as <c>tt hh:mm</c>.</summary>
    public static bool Shows24Hours(CultureInfo system) => system.DateTimeFormat.ShortTimePattern.Contains('H');

    /// <summary>How long it takes until today is yesterday.</summary>
    public static TimeSpan UntilTomorrow(DateTimeOffset now, TimeZoneInfo zone)
    {
        var local = TimeZoneInfo.ConvertTime(now, zone).DateTime;
        return local.Date.AddDays(1) - local;
    }

    /// <summary>Where the user is.</summary>
    public DateOnly DayOf(DateTimeOffset moment) => DateOnly.FromDateTime(Local(moment));

    /// <summary>Above the captures of a day: today, yesterday or the date, with the year only if it is another one.</summary>
    public string Title(DateOnly day)
    {
        if (day == Today) return text("history.today");
        if (day == Today.AddDays(-1)) return text("history.yesterday");
        return day.Year == Today.Year ? Format(day, IsEnglish ? "dddd, MMMM d" : "M月d日 dddd") : Full(day);
    }

    public string Time(DateTimeOffset moment) => Local(moment).ToString(TimeFormat, _culture);

    public string Moment(DateTimeOffset moment)
    {
        var format = IsEnglish ? $"MMMM d, yyyy, {TimeFormat}" : $"yyyy年M月d日 {TimeFormat}";
        return Local(moment).ToString(format, _culture);
    }

    /// <summary>
    /// What people type to find the captures of a day, one form on each line: its name, the weekday, the month, or the date in some form.
    /// </summary>
    public string Words(DateOnly day)
    {
        List<string> forms =
        [
            Title(day), Full(day),
            Format(day, "yyyy-MM-dd"), Format(day, "yyyy'/'M'/'d"), Format(day, "M'/'d"), Format(day, "yyyy'/'MM'/'dd"),
        ];
        var weekday = s_shortDays[(int)day.DayOfWeek];
        switch (language)
        {
            case Languages.English:
                forms.AddRange([Format(day, "ddd, MMM d"), Format(day, "d MMMM yyyy"), Format(day, "M'/'d'/'yyyy")]);
                break;
            case Languages.TraditionalChinese:
                forms.AddRange([$"週{weekday}", $"禮拜{weekday}"]);
                break;
            case Languages.SimplifiedChinese:
                forms.AddRange([$"周{weekday}", $"礼拜{weekday}"]);
                break;
        }
        return string.Join('\n', forms);
    }

    private string TimeFormat => (has24Hours, language) switch
    {
        (true, _) => "HH:mm",
        (_, Languages.English) => "h:mm tt",
        (_, Languages.Japanese) => "tth:mm",
        _ => "tt h:mm",
    };

    private string Full(DateOnly day) => Format(day, IsEnglish ? "dddd, MMMM d, yyyy" : "yyyy年M月d日 dddd");

    private string Format(DateOnly day, string format) => day.ToString(format, _culture);

    private DateTime Local(DateTimeOffset moment) => TimeZoneInfo.ConvertTime(moment, zone).DateTime;
}
