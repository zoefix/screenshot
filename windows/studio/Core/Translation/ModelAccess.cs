namespace Screenshot.Studio.Translation;

/// <summary>A model and the way to it, as all programs write it down (windows/translation/src/access.rs).</summary>
/// <param name="Service">What the core calls the service.</param>
/// <param name="Protocol">The language in which it is spoken to.</param>
/// <param name="Key">Empty when there is none, or when the one that is kept is meant.</param>
public sealed record ModelAccess(string Service, string Protocol, string Endpoint, ModelChoice Model, ModelOptions Options, string Key)
{
    /// <summary>The key must not get into a log by accident, whoever writes down this or something around it.</summary>
    public override string ToString() => $"ModelAccess({Service})";
}

/// <summary>A model that the user can choose, or has chosen.</summary>
/// <param name="Id">What a request needs. Empty as long as none was chosen.</param>
/// <param name="Name">What people read.</param>
public sealed record ModelChoice(string Id, string Name, ModelTraits Traits)
{
    public static ModelChoice None { get; } = new("", "", ModelTraits.Unknown);

    public bool IsNone => Id.Length == 0;

    /// <summary>What the settings keep: JSON in a text, or nothing for none.</summary>
    public string Text => IsNone ? "" : ModelJson.Text(writer => ModelJson.Write(writer, this));

    /// <summary>None for a text that makes no sense.</summary>
    public static ModelChoice Read(string text) => ModelJson.ReadText(text, ModelJson.ReadChoice) ?? None;
}

/// <summary>What a model can do, as far as its service has said or an attempt has shown.</summary>
/// <param name="Sees">It understands images. Null if nobody knows.</param>
/// <param name="Efforts">
/// How long it can be asked to think, from the quickest step to the most thorough one. Null if nobody knows, and empty if there is no
/// choice.
/// </param>
/// <param name="Without">What it has refused: those of <see cref="ModelWish"/>, and a few that are only the business of the app.</param>
public sealed record ModelTraits(bool? Sees, IReadOnlyList<string>? Efforts, IReadOnlyList<string> Without)
{
    public static ModelTraits Unknown { get; } = new(null, null, []);

    /// <summary>Whether there is any use in showing it the picture.</summary>
    public bool MaySee => Sees != false && !Without.Contains(ModelWish.Image);

    /// <summary>The user wants to try it once more, or has changed something about it.</summary>
    public ModelTraits Forgetting(string wish) => this with { Without = [.. Without.Where(other => other != wish)] };

    public bool Equals(ModelTraits? other) =>
        other is not null && Sees == other.Sees && IsSame(Efforts, other.Efforts) && IsSame(Without, other.Without);

    public override int GetHashCode() => HashCode.Combine(Sees, Efforts?.Count, Without.Count);

    private static bool IsSame(IReadOnlyList<string>? one, IReadOnlyList<string>? other) =>
        one is null || other is null ? one is null && other is null : one.SequenceEqual(other);
}

/// <summary>How the user wants a model to work. Whatever is null is up to the app.</summary>
/// <param name="Limit">The longest answer in tokens, thoughts included.</param>
/// <param name="SendsPicture">The picture helps the model to understand what the texts are about.</param>
/// <param name="Extras">More fields for every request, as a JSON object.</param>
public sealed record ModelOptions(string? Effort, double? Temperature, int? Limit, bool SendsPicture, string Extras);

/// <summary>What the user can ask of a model and the model may refuse, by the names of the core.</summary>
public static class ModelWish
{
    public const string Image = "image";
    public const string Effort = "effort";
    public const string Temperature = "temperature";
    public const string Limit = "limit";
    public const string Extras = "extras";

    public static IReadOnlyList<string> All { get; } = [Image, Effort, Temperature, Limit, Extras];
}
