using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Messages;

public enum WindowKind
{
    Settings,

    /// <summary>The steps after the first start.</summary>
    Guide,
    Update,
}

/// <summary>The pages of the settings, in the order of the sidebar.</summary>
public enum Pane
{
    General,
    Shortcuts,
    Capture,
    Style,
    Privacy,
    About,
}

/// <summary>What the program that stays open says. The other side is windows/settings/src/messages.rs.</summary>
public abstract record ToStudio
{
    private ToStudio()
    {
    }

    /// <summary>Comes first, and never changes.</summary>
    /// <param name="SaveFolder">Where images go as long as the user has chosen nothing.</param>
    /// <param name="Backdrops">The folder with the user's own backdrops.</param>
    /// <param name="Wallpaper">The picture on the desktop, if there is one.</param>
    public sealed record About(string Version, string SaveFolder, string Backdrops, string? Wallpaper) : ToStudio;

    /// <summary>Every setting with its value: at the start, and whenever something has changed, whoever did it.</summary>
    public sealed record Settings(IReadOnlyDictionary<string, object?> Values) : ToStudio;

    /// <summary>Shows a window, or brings it to the front.</summary>
    public sealed record Show(WindowKind Window, Pane? Pane) : ToStudio;

    /// <summary>The names of the settings with hot keys that another program has already.</summary>
    public sealed record TakenKeys(IReadOnlyList<string> Names) : ToStudio;

    public sealed record Update(UpdateState State) : ToStudio;

    /// <summary>The formats that this computer can write. Comes a moment after the start, and until then all of them count.</summary>
    public sealed record Formats(IReadOnlyList<ImageFormat> Names) : ToStudio;

    /// <summary>Something that the user has asked for did not work.</summary>
    /// <param name="Text">The key of a text.</param>
    public sealed record Problem(string Text) : ToStudio;

    /// <summary>The user has captured something in the guide.</summary>
    public sealed record Tried : ToStudio;

    /// <summary>Ends the program.</summary>
    public sealed record Close : ToStudio;
}
