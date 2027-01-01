using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Pictures;

/// <summary>Something to take a picture of.</summary>
/// <param name="Name">The beginning of the name of the file.</param>
/// <param name="Arrange">Brings the window into the state that the picture shows.</param>
internal sealed record Shot(string Name, WindowKind Window, Action<Subject> Arrange)
{
    /// <summary>What can only be done after everything was read from files that the window shows by then.</summary>
    public Action<Subject>? Then { get; init; }

    /// <summary>Somebody has not captured anything yet.</summary>
    public bool HasNoCaptures { get; init; }

    /// <summary>Others show the same words, so one language is enough, in the light and in the dark.</summary>
    public bool HasOneLanguage { get; init; }

    /// <summary>Settings that are different from the usual ones.</summary>
    public IReadOnlyList<(Setting Setting, object? Value)> Changes { get; init; } = [];

    /// <summary>Something in it never stops moving, so there is no point in waiting for it.</summary>
    public bool IsRestless { get; init; }

    /// <summary>Something lies on the window that ends with it, so only the top of the page is worth a picture.</summary>
    public bool IsCovered { get; init; }
}
