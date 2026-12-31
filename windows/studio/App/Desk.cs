using Microsoft.UI.Dispatching;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Resident;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio;

/// <summary>What all windows share: the settings, everything else that the other program has said, and the way back to it.</summary>
internal sealed class Desk
{
    private readonly ILink _link;
    private readonly DispatcherQueueTimer _clock;
    private HashSet<string> _taken = [];

    public Desk(ILink link)
    {
        _link = link;
        _clock = DispatcherQueue.GetForCurrentThread().CreateTimer();
        _clock.IsRepeating = false;
        Preferences = new PreferenceModel(link.Send, Wake, TimeProvider.System);
        _clock.Tick += (_, _) => Preferences.Tick();
        Recorder = new KeyRecorder(
            isPaused => Send(new FromStudio.PauseKeys(isPaused)), (slot, key) => Preferences.Set(slot.Setting(), key));
        Preferences.Changed += Follow;
        FollowLanguage();
    }

    /// <summary>Another program has a hot key of ours, or has given it back.</summary>
    public event Action? TakenChanged;

    public event Action? UpdateChanged;

    /// <summary>Now it is known which formats this computer can write.</summary>
    public event Action? FormatsChanged;

    /// <summary>One window asks for another one.</summary>
    public event Action<WindowKind>? Wanted;

    /// <summary>Something that the user has asked for did not work. Gets the text.</summary>
    public event Action<string>? Failed;

    /// <summary>The user has captured something in the guide.</summary>
    public event Action? Tried;

    public PreferenceModel Preferences { get; }

    public KeyRecorder Recorder { get; }

    public ToStudio.About About { get; private set; } = new("", "", "", null);

    public UpdateState Update { get; private set; } = new UpdateState.Unknown();

    /// <summary>What this computer can write. Null as long as nobody knows.</summary>
    public IReadOnlyList<ImageFormat>? Formats { get; private set; }

    public bool IsTaken(Setting key) => _taken.Contains(key.Name);

    public void Send(FromStudio message)
    {
        Preferences.Flush();
        _link.Send(message);
    }

    public void AskForUpdateWindow() => Wanted?.Invoke(WindowKind.Update);

    /// <summary>Everything but what is about the windows themselves.</summary>
    public void Receive(ToStudio message)
    {
        switch (message)
        {
            case ToStudio.About about:
                About = about;
                break;
            case ToStudio.Settings settings:
                Preferences.Confirm(settings.Values);
                // The user may have kept what the app came with, and then nothing has changed.
                FollowLanguage();
                FollowShield();
                break;
            case ToStudio.TakenKeys taken:
                _taken = [.. taken.Names];
                TakenChanged?.Invoke();
                break;
            case ToStudio.Update update:
                Update = update.State;
                UpdateChanged?.Invoke();
                break;
            case ToStudio.Formats formats:
                Formats = formats.Names;
                FormatsChanged?.Invoke();
                break;
            case ToStudio.Problem problem:
                Failed?.Invoke(Explain(problem.Text));
                break;
            case ToStudio.Tried:
                Tried?.Invoke();
                break;
        }
    }

    /// <summary>The text for what went wrong. The other program may know more reasons than this one.</summary>
    public static string Explain(string problem) => Texts.Find(problem) ?? Texts.Of("studio.problem.unknown");

    private void Follow(string name)
    {
        if (name == Key.Language.Name) FollowLanguage();
        if (name == Key.ExcludeOwnWindows.Name) FollowShield();
    }

    private void FollowLanguage()
    {
        var language = Languages.Choose(Preferences.Get(Key.Language), Computer.PreferredLanguages());
        if (language == Texts.Language) return;
        Computer.SpeakToControls(Languages.Culture(language).Name);
        Texts.Use(language);
    }

    private void FollowShield() => Shield.Raise(Preferences.Get(Key.ExcludeOwnWindows));

    private void Wake(TimeSpan time)
    {
        _clock.Stop();
        _clock.Interval = time > TimeSpan.FromMilliseconds(1) ? time : TimeSpan.FromMilliseconds(1);
        _clock.Start();
    }
}
