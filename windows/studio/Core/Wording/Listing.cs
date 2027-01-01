namespace Screenshot.Studio.Wording;

/// <summary>Several things in the middle of a sentence.</summary>
public static class Listing
{
    /// <param name="language">One of <see cref="Languages.All"/>.</param>
    public static string Join(string[] things, string language) => (things, language) switch
    {
        ([], _) => "",
        ([var only], _) => only,
        ([var one, var other], Languages.English) => $"{one} and {other}",
        ([.. var first, var last], Languages.English) => $"{string.Join(", ", first)}, and {last}",
        (_, Languages.Japanese) => string.Join('、', things),
        ([.. var first, var last], _) => $"{string.Join('、', first)}和{last}",
    };
}
