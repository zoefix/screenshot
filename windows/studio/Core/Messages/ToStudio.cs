using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Messages;

public enum WindowKind
{
    Settings,

    /// <summary>The steps after the first start.</summary>
    Guide,
    Update,
    History,

    /// <summary>There can be one for each capture.</summary>
    Editor,

    /// <summary>There can be one for each movie.</summary>
    Movie,
}

/// <summary>The pages of the settings, in the order of the sidebar.</summary>
public enum Pane
{
    General,
    Shortcuts,
    Capture,
    Style,
    Recording,
    Translation,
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
    /// <param name="History">The folder with the captures that are kept. It does not have to be there yet.</param>
    public sealed record About(string Version, string SaveFolder, string Backdrops, string? Wallpaper, string History) : ToStudio;

    /// <summary>Every setting with its value: at the start, and whenever something has changed, whoever did it.</summary>
    public sealed record Settings(IReadOnlyDictionary<string, object?> Values) : ToStudio;

    /// <summary>Shows a window, or brings it to the front.</summary>
    /// <param name="Capture">The one that the editor opens.</param>
    /// <param name="Movie">The path of the one to cut.</param>
    public sealed record Show(WindowKind Window, Pane? Pane, string? Capture, string? Movie) : ToStudio;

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

    /// <summary>What <see cref="FromStudio.Use"/> has asked for is done.</summary>
    /// <param name="Files">Only for <see cref="CaptureAction.Save"/> and <see cref="CaptureAction.Export"/>, one for each capture.</param>
    public sealed record Used(IReadOnlyList<string> Captures, CaptureAction Action, IReadOnlyList<string> Files) : ToStudio;

    /// <summary>The answer to <see cref="FromStudio.ModelKey"/> with the same number. A key that is kept never comes along.</summary>
    /// <param name="IsKept">There is a key for the address now.</param>
    /// <param name="Check">Only for <see cref="KeyAction.Check"/>.</param>
    public sealed record ModelKey(uint Id, bool IsKept, ModelCheck? Check) : ToStudio;

    /// <summary>The answer to <see cref="FromStudio.LookAtAssistants"/>. Without the program that asks them there are none.</summary>
    public sealed record Assistants(IReadOnlyList<AssistantReport> Reports) : ToStudio;

    /// <summary>Ends the program.</summary>
    public sealed record Close : ToStudio;
}
