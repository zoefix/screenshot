namespace Screenshot.Studio.Wording;

/// <summary>Dates and sizes as people write them in the languages of the app.</summary>
public static class Moments
{
    /// <param name="moment">Any time zone. What counts is the day where the user is.</param>
    public static string Day(DateTimeOffset moment, string language) =>
        moment.LocalDateTime.ToString(DayFormat(language), Languages.Culture(language));

    public static string Time(DateTimeOffset moment, string language)
    {
        var format = DayFormat(language) + (language == Languages.English ? ", h:mm tt" : " HH:mm");
        return moment.LocalDateTime.ToString(format, Languages.Culture(language));
    }

    /// <summary>Counted like in the File Explorer.</summary>
    public static string Megabytes(long bytes) => FormattableString.Invariant($"{Math.Max(bytes / 1048576.0, 0.1):0.0} MB");

    private static string DayFormat(string language) => language == Languages.English ? "MMMM d, yyyy" : "yyyy年M月d日";
}
