using System.Globalization;
using Microsoft.UI.Dispatching;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Reading;
using Screenshot.Studio.Resident;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio;

/// <summary>What all windows share: the settings, everything else that the other program has said, and the way back to it.</summary>
internal sealed class Desk
{
    /// <summary>As long as it may take to make something of twenty large captures.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMinutes(3);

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
        Jobs = new CaptureJobs(Send, s_patience);
        Captures = new CaptureStore("");
        Reader = new CaptureReader("", AppPlaces.Reader);
        Translation = new TranslationSetup(Preferences, Send, RegionInfo.CurrentRegion.TwoLetterISORegionName);
        Preferences.Changed += Follow;
        FollowLanguage();
    }

    /// <summary>Another program has a hot key of ours, or has given it back.</summary>
    public event Action? TakenChanged;

    public event Action? UpdateChanged;

    /// <summary>Now it is known which formats this computer can write.</summary>
    public event Action? FormatsChanged;

    /// <summary>One window asks for another one. Gets the page or the capture as well, if it is about one.</summary>
    public event Action<WindowKind, Pane?, string?>? Wanted;

    /// <summary>Captures were deleted here, so nobody can edit them any more. Gets their identifiers.</summary>
    public event Action<IReadOnlyCollection<string>>? Deleted;

    /// <summary>Something that the user has asked for did not work. Gets the text.</summary>
    public event Action<string>? Failed;

    /// <summary>A picture from elsewhere did not become a capture. Gets the key of a text.</summary>
    public event Action<string>? ImportFailed;

    /// <summary>The user has captured something in the guide.</summary>
    public event Action? Tried;

    public PreferenceModel Preferences { get; }

    public KeyRecorder Recorder { get; }

    public ToStudio.About About { get; private set; } = new("", "", "", null, "");

    /// <summary>The captures that are kept on this computer.</summary>
    public ICaptureStore Captures { get; private set; }

    /// <summary>Finds out what is written in them.</summary>
    public ICaptureReader Reader { get; set; }

    /// <summary>Puts words on the clipboard. Tells whether that has worked.</summary>
    public Func<string, Task<bool>> CopyText { get; set; } = Copying.Copy;

    /// <summary>What the other program makes of them.</summary>
    public CaptureJobs Jobs { get; }

    /// <summary>Whoever plays movies, makes other files of them, and knows the microphones and cameras.</summary>
    public MovieTools Movies { get; set; } = MovieTools.Usual;

    /// <summary>Who translates, and what has become of connecting them.</summary>
    public TranslationSetup Translation { get; private set; }

    public UpdateState Update { get; private set; } = new UpdateState.Unknown();

    /// <summary>What this computer can write. Null as long as nobody knows.</summary>
    public IReadOnlyList<ImageFormat>? Formats { get; private set; }

    public bool IsTaken(Setting key) => _taken.Contains(key.Name);

    public void Send(FromStudio message)
    {
        Preferences.Flush();
        _link.Send(message);
    }

    public void AskForUpdateWindow() => Wanted?.Invoke(WindowKind.Update, null, null);

    /// <param name="capture">The one that the editor opens.</param>
    /// <param name="pane">The page that the settings show.</param>
    public void AskFor(WindowKind window, string? capture = null, Pane? pane = null) => Wanted?.Invoke(window, pane, capture);

    public void TellOfDeleted(IReadOnlyCollection<string> captures) => Deleted?.Invoke(captures);

    /// <summary>As if nobody had connected anything yet, because a picture must not depend on the one before it.</summary>
    /// <param name="country">The code of the user's, such as <c>TW</c>.</param>
    public void ForgetConnections(string country) => Translation = new TranslationSetup(Preferences, Send, country);

    /// <summary>Everything but what is about the windows themselves.</summary>
    public void Receive(ToStudio message)
    {
        switch (message)
        {
            case ToStudio.About about:
                About = about;
                Captures = new CaptureStore(about.History);
                Reader = new CaptureReader(about.History, AppPlaces.Reader);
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
            case ToStudio.Used used:
                Jobs.Take(used);
                break;
            case ToStudio.Problem { Text: "open.failed" or "history.open.failed" } refused:
                ImportFailed?.Invoke(refused.Text);
                break;
            case ToStudio.Problem problem:
                if (!Jobs.Take(problem)) Failed?.Invoke(Explain(problem.Text));
                break;
            case ToStudio.Tried:
                Tried?.Invoke();
                break;
            case ToStudio.ModelKey answer:
                Translation.Take(answer);
                break;
            case ToStudio.Assistants answer:
                Translation.Take(answer);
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
