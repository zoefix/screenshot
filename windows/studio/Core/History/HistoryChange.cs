namespace Screenshot.Studio.History;

/// <summary>Something has happened to captures.</summary>
/// <param name="Ids">These were added, changed or removed. Null when so much has happened that nobody knows.</param>
public sealed record HistoryChange(IReadOnlySet<string>? Ids)
{
    public static HistoryChange Everything { get; } = new((IReadOnlySet<string>?)null);

    /// <summary>The capture that a path belongs to, or null.</summary>
    /// <param name="root">The folder of the history.</param>
    /// <param name="path">
    /// Of a capture or of one of its files. While a capture is written or deleted, its folder has another name, so nothing counts until it
    /// is complete.
    /// </param>
    public static string? IdIn(string root, string? path)
    {
        if (path is null || !path.StartsWith(root, StringComparison.OrdinalIgnoreCase)) return null;
        var name = path[root.Length..].Split(['\\', '/'], 2, StringSplitOptions.RemoveEmptyEntries).FirstOrDefault();
        return IsId(name) ? name : null;
    }

    /// <summary>A UUID in capital letters, which is what the folders of captures are called.</summary>
    public static bool IsId(string? name) => Guid.TryParseExact(name, "D", out _) && name == name.ToUpperInvariant();
}
