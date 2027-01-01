using System.Globalization;
using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Finding;

/// <summary>Finds settings by what people call them.</summary>
public static class Search
{
    private const CompareOptions Loosely =
        CompareOptions.IgnoreCase | CompareOptions.IgnoreNonSpace | CompareOptions.IgnoreWidth | CompareOptions.IgnoreKanaType;

    /// <summary>
    /// Every word has to appear in the name of a setting or around it. Those that have all of them in their name come first, and
    /// otherwise the order is that of the pages.
    /// </summary>
    /// <param name="text">The text for a key.</param>
    public static IReadOnlyList<Entry> Find(string query, Func<string, string> text)
    {
        var words = query.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
        if (words.Length == 0) return [];
        return
        [
            .. Catalogue.All
                .Select(entry => (Entry: entry, Rank: Rank(entry, words, text)))
                .Where(found => found.Rank is not null)
                .OrderBy(found => found.Rank)
                .Select(found => found.Entry),
        ];
    }

    /// <summary>The key of the name of a page.</summary>
    public static string Title(Pane pane) => pane switch
    {
        Pane.General => "studio.pane.general",
        Pane.Shortcuts => "studio.pane.shortcuts",
        Pane.Capture => "studio.pane.capture",
        Pane.Style => "studio.pane.style",
        Pane.Recording => "studio.pane.recording",
        Pane.Translation => "studio.pane.translation",
        Pane.Privacy => "studio.pane.privacy",
        Pane.About => "studio.pane.about",
        _ => throw new ArgumentOutOfRangeException(nameof(pane), pane, null),
    };

    /// <summary>The lower, the better. Null for what does not fit at all.</summary>
    private static int? Rank(Entry entry, string[] words, Func<string, string> text)
    {
        var name = text(entry.Name);
        if (HasAll(name)) return 0;
        string[] parts = [name, .. entry.Texts.Select(text), .. entry.Words];
        var around = string.Join('\n', parts);
        if (HasAll(around)) return 1;
        // Whoever looks for a page finds everything on it.
        return HasAll($"{around}\n{text(Title(entry.Pane))}") ? 2 : null;

        bool HasAll(string content) => words.All(word => CultureInfo.InvariantCulture.CompareInfo.IndexOf(content, word, Loosely) >= 0);
    }
}
