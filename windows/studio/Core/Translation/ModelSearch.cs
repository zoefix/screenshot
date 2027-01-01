namespace Screenshot.Studio.Translation;

/// <summary>Finds models among hundreds of them, however people write their names.</summary>
public static class ModelSearch
{
    /// <summary>Parts of the names of small models. They translate well enough, answer fast and cost a fraction.</summary>
    private static readonly string[] s_quick = ["flash", "haiku", "luna", "mini", "small", "turbo", "lite"];

    /// <summary>The models that have every word in their name. Neither capitals nor hyphens and dots matter.</summary>
    public static IReadOnlyList<ModelChoice> Find(string query, IReadOnlyList<ModelChoice> models)
    {
        var words = query.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries).Select(Plain).Where(word => word.Length > 0).ToList();
        return words.Count == 0
            ? models
            : [.. models.Where(model => Plain(model.Id + model.Name) is var name && words.TrueForAll(name.Contains))];
    }

    /// <summary>What somebody has typed, if it could be the name of a model that is not on the list. Null if not.</summary>
    public static string? Other(string query, IReadOnlyList<ModelChoice> models)
    {
        var name = query.Trim();
        return name.Length == 0 || name.Any(char.IsWhiteSpace) || models.Any(model => model.Id == name) ? null : name;
    }

    /// <summary>The one to begin with. The user can choose any other.</summary>
    public static ModelChoice? Suggest(IReadOnlyList<ModelChoice> models) =>
        models.FirstOrDefault(model => s_quick.Any(part => model.Id.Contains(part, StringComparison.OrdinalIgnoreCase)))
        ?? models.FirstOrDefault();

    private static string Plain(string text) => string.Concat(text.Where(char.IsLetterOrDigit)).ToLowerInvariant();
}
