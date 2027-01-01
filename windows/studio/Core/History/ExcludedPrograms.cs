namespace Screenshot.Studio.History;

/// <summary>
/// The programs whose captures are not kept, as the setting stores them: an identifier on each line. That is the package family of a
/// packaged app, and otherwise the file name of the program in lower case.
/// </summary>
public sealed class ExcludedPrograms
{
    private readonly List<string> _identifiers = [];

    public ExcludedPrograms(string text)
    {
        foreach (var line in text.Split(['\r', '\n'])) Add(line);
    }

    /// <summary>In the order in which they were added.</summary>
    public IReadOnlyList<string> Identifiers => _identifiers;

    public string Text => string.Join('\n', _identifiers);

    /// <summary>What a program without a package is called. Null for a path without one.</summary>
    public static string? IdentifierOf(string path)
    {
        var name = path[(path.LastIndexOfAny(['\\', '/']) + 1)..].Trim();
        return name.Length == 0 ? null : name.ToLowerInvariant();
    }

    /// <summary>Like Windows, this makes no difference between capital and small letters.</summary>
    public bool Contains(string identifier) => _identifiers.Contains(identifier.Trim(), StringComparer.OrdinalIgnoreCase);

    /// <summary>Leaves out what is there already, and what is no identifier.</summary>
    public void Add(string identifier)
    {
        var tidy = identifier.Trim();
        if (tidy.Length > 0 && !tidy.AsSpan().ContainsAny('\r', '\n') && !Contains(tidy)) _identifiers.Add(tidy);
    }

    public void Remove(string identifier) =>
        _identifiers.RemoveAll(one => one.Equals(identifier, StringComparison.OrdinalIgnoreCase));
}
