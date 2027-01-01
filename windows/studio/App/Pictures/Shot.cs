using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Pictures;

/// <summary>In how many ways there is a picture of something. All of them together must not take long.</summary>
internal enum Coverage
{
    /// <summary>In every language, also where there is little room, and in the dark.</summary>
    Everything,

    /// <summary>Its texts fit as soon as there is enough room.</summary>
    Languages,

    /// <summary>There is hardly any text in it, but it looks different with less room.</summary>
    Sizes,

    /// <summary>Only its colors can be different.</summary>
    Colors,

    /// <summary>Everything about it that could be different is in other pictures already.</summary>
    Single,
}

/// <summary>Something to take a picture of.</summary>
/// <param name="Name">The beginning of the name of the file.</param>
/// <param name="Arrange">Brings the window into the state that the picture shows.</param>
internal sealed record Shot(string Name, WindowKind Window, Action<Subject> Arrange)
{
    public Coverage Coverage { get; init; }

    /// <summary>What can only be done after everything was read from files that the window shows by then.</summary>
    public Action<Subject>? Then { get; init; }

    /// <summary>Somebody has not captured anything yet.</summary>
    public bool HasNoCaptures { get; init; }

    /// <summary>What happens to the movie, if it is about one.</summary>
    public MovieFate Fate { get; init; }

    /// <summary>What happens when somebody connects a service, if it is about that.</summary>
    public ModelFate Models { get; init; }

    /// <summary>Settings that are different from the usual ones.</summary>
    public IReadOnlyList<(Setting Setting, object? Value)> Changes { get; init; } = [];

    /// <summary>Something in it never stops moving, so there is no point in waiting for it.</summary>
    public bool IsRestless { get; init; }

    /// <summary>Something lies on the window that ends with it, so only the top of the page is worth a picture.</summary>
    public bool IsCovered { get; init; }
}
