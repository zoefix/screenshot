namespace Screenshot.Studio.Messages;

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
}
