using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Messages;

/// <summary>What is to happen with the key of a service. Only the program that stays open gets to the keys.</summary>
public enum KeyAction
{
    /// <summary>Only asks whether there is a key for the address.</summary>
    Look,

    /// <summary>
    /// Tries to reach the service, with the key that comes along or, when that is empty, with the one that is kept for this very address.
    /// </summary>
    Check,

    /// <summary>Keeps the key that comes along for the address, in place of the one before.</summary>
    Keep,
    Forget,
}

public static class KeyActions
{
    /// <summary>The names in the messages.</summary>
    public static Names<KeyAction> Names { get; } = new(
        (KeyAction.Look, "look"), (KeyAction.Check, "check"), (KeyAction.Keep, "keep"), (KeyAction.Forget, "forget"));
}

/// <summary>What this program asks of the one that stays open.</summary>
public abstract record FromStudio
{
    private FromStudio()
    {
    }

    /// <summary>The answer is <see cref="ToStudio.Settings"/>.</summary>
    /// <param name="Value">A truth value, a number or a text. Nothing for what the app came with.</param>
    public sealed record Change(string Name, object? Value) : FromStudio;

    /// <summary>While the user presses a new hot key, the old ones must not do anything.</summary>
    public sealed record PauseKeys(bool IsPaused) : FromStudio;

    /// <summary>A picture from a file becomes the backdrop.</summary>
    public sealed record AddBackdrop(string Path) : FromStudio;

    /// <summary>Starts a capture. In the guide <see cref="ToStudio.Tried"/> is the answer.</summary>
    public sealed record Capture : FromStudio;

    public sealed record GuideDone : FromStudio;

    public sealed record CheckForUpdates : FromStudio;

    public sealed record InstallUpdate : FromStudio;

    public sealed record SkipVersion(string Version) : FromStudio;

    /// <summary>The answer is <see cref="ToStudio.Used"/> or <see cref="ToStudio.Problem"/>.</summary>
    /// <param name="Captures">The identifiers of captures in the history.</param>
    /// <param name="Scale">
    /// How many times as many pixels the images get in both directions, if somebody wants them smaller. Counts for copies and for files.
    /// </param>
    public sealed record Use(IReadOnlyList<string> Captures, CaptureAction Action, double Scale = 1) : FromStudio;

    /// <summary>A movie was made in this file, or something else of one. The clipboard gets it if the user wants that.</summary>
    public sealed record Made(string Path) : FromStudio;

    /// <summary>Files with pictures from elsewhere. Each becomes a capture and opens in the editor.</summary>
    public sealed record Import(IReadOnlyList<string> Paths) : FromStudio;

    /// <summary>
    /// The answer is <see cref="ToStudio.ModelKey"/> with the same number. A new <see cref="KeyAction.Check"/> takes the place of the one
    /// before, which gets no answer any more.
    /// </summary>
    public sealed record ModelKey(uint Id, KeyAction Action, ModelAccess Access) : FromStudio;

    /// <summary>
    /// Which assistants there are on this computer, and what they can think with. The answer is <see cref="ToStudio.Assistants"/>.
    /// </summary>
    public sealed record LookAtAssistants : FromStudio;

    /// <summary>
    /// This program ends now and hears nothing any more. Whatever was asked for after that is for the next one.
    /// </summary>
    /// <param name="Shown">How often it has heard <see cref="ToStudio.Show"/>.</param>
    public sealed record Leaving(uint Shown) : FromStudio;
}
