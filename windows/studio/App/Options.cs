namespace Screenshot.Studio;

/// <summary>What the program is to do.</summary>
internal abstract record Options
{
    public const string Usage = """
        Screenshot Studio.exe                                       opens the settings, through Screenshot.exe
        Screenshot Studio.exe --child                               shows windows for the program that has started it
        Screenshot Studio.exe --pictures <folder> [--only <names>]  takes pictures of all windows, or only of those with one of the
                                                                    names in theirs, such as --only settings-style+dark,guide
        """;

    private Options()
    {
    }

    /// <summary>Null when the arguments make no sense.</summary>
    public static Options? Parse(IReadOnlyList<string> arguments) => arguments switch
    {
        [] => new Alone(),
        ["--child"] => new Child(),
        ["--pictures", var folder] when IsPlace(folder) => new Pictures(folder, []),
        ["--pictures", var folder, "--only", var words] when IsPlace(folder) => new Pictures(
            folder, words.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)),
        _ => null,
    };

    private static bool IsPlace(string folder) => folder.Length > 0 && !folder.StartsWith('-');

    /// <summary>Somebody has started it by hand.</summary>
    public sealed record Alone : Options;

    public sealed record Child : Options;

    /// <param name="Only">Empty for all of them.</param>
    public sealed record Pictures(string Folder, IReadOnlyList<string> Only) : Options;
}
