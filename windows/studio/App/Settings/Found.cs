using Screenshot.Studio.Finding;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings;

/// <summary>A line below the search field. Public, because XAML reads it.</summary>
public sealed partial class Found
{
    private Found(Entry? entry, string name, string place) => (Entry, Name, Place) = (entry, name, place);

    public string Name { get; }

    /// <summary>The page that it is on, or something else worth knowing.</summary>
    public string Place { get; }

    /// <summary>What leads there. Null where there is nothing to be found.</summary>
    internal Entry? Entry { get; }

    /// <summary>What screen readers say.</summary>
    public override string ToString() => $"{Name}, {Place}";

    /// <summary>The best ones for what somebody has typed, or a line that says that there are none.</summary>
    internal static List<Found> For(string query)
    {
        const int most = 8;
        if (string.IsNullOrWhiteSpace(query)) return [];
        var entries = Search.Find(query, T).Take(most);
        List<Found> found = [.. entries.Select(entry => new Found(entry, T(entry.Name), T(Search.Title(entry.Pane))))];
        return found.Count > 0 ? found : [new Found(null, T("studio.search.none"), T("studio.search.none.note"))];
    }
}
