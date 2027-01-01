using Microsoft.UI.Xaml;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>What recordings become, what is to be heard and seen in them, and the last seconds that are kept all the time.</summary>
internal sealed partial class RecordingPage : SettingsPage
{
    /// <summary>Pictures in each second.</summary>
    private static readonly int[] s_rates = [30, 60];

    // In seconds
    private static readonly int[] s_countdowns = [0, 3, 5];
    private static readonly int[] s_lengths = [15, 30, 60];

    private readonly Window _window;
    private readonly DeviceLists _devices;
    private readonly List<(SettingCard Card, Setting<bool> Switch, Consent Consent)> _refusals = [];

    public RecordingPage(Desk desk, WindowFrame frame)
        : base(desk)
    {
        _window = frame.Window;
        _devices = new DeviceLists(desk, Binder);
        AddFormat();
        AddSounds();
        AddPicture();
        AddReplay();
        Binder.Follow(ShowRefusals, Key.RecordsMicrophone, Key.ShowsCamera);
        _devices.Look();
        _window.Activated += OnActivated;
    }

    internal override void Leave()
    {
        base.Leave();
        _window.Activated -= OnActivated;
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    private static string Seconds(int count) => Texts.Of("record.countdown.value", count);

    private void AddFormat()
    {
        var format = Card(
            "movie.format", "\uE8B2",
            Binder.Choice(Key.RecordFormat, Choices.RecordFormats.All, one => MovieFormats.Of(one).DisplayName()));
        var rate = Card(
            "record.rate", "\uE8B9", Binder.Choice(Key.RecordRate, s_rates, count => Texts.Of("record.rate.value", count)));
        var scale = Card(
            "studio.style.scale", "\uE740",
            Binder.Choice(Key.RecordScale, Choices.Scales.All, one => T($"studio.scale.{Choices.Scales.Of(one)}")));
        Card(
            "record.countdown", "\uE916",
            Binder.Choice(Key.Countdown, s_countdowns, count => count == 0 ? T("record.countdown.none") : Seconds(count)));
        Card("studio.recording.copy", "\uE8C8", Binder.Switch(Key.CopyRecording), "studio.recording.copy.note");
        Binder.Follow(
            () =>
            {
                var chosen = Preferences.Get(Key.RecordFormat);
                format.Description = T($"record.format.{Choices.RecordFormats.Of(chosen)}");
                // How large and how fast an animation is follows from what it shows.
                rate.Visibility = scale.Visibility = Shown(!chosen.IsAnimation());
            },
            Key.RecordFormat);
    }

    private void AddSounds()
    {
        Section("studio.recording.sound");
        var system = Card("record.systemSound", "\uE767", Binder.Switch(Key.RecordsSystemSound));
        var microphone = Group("record.microphone", "\uE720", Binder.Switch(Key.RecordsMicrophone));
        var device = Card(microphone, "studio.recording.microphone", _devices.Microphones);
        Binder.Follow(() => device.IsEnabled = Preferences.Get(Key.RecordsMicrophone), Key.RecordsMicrophone);
        AddRefusal("studio.recording.microphone.denied", Key.RecordsMicrophone, Consent.Microphone);
        Binder.Follow(
            () =>
            {
                // Nobody hears anything in an animation.
                var hasSound = !Preferences.Get(Key.RecordFormat).IsAnimation();
                (system.IsEnabled, microphone.Expander.IsEnabled) = (hasSound, hasSound);
            },
            Key.RecordFormat);
    }

    /// <summary>What is to be seen besides the screen itself.</summary>
    private void AddPicture()
    {
        Section("movie.picture");
        var camera = Group("record.camera", "\uE960", Binder.Switch(Key.ShowsCamera), "studio.recording.camera.note");
        SettingCard[] rows =
        [
            Card(camera, "studio.recording.camera", _devices.Cameras),
            Card(
                camera, "record.camera.shape",
                Binder.Segments(
                    Key.CameraShape, Choices.CameraShapes.All, shape => T($"record.camera.shape.{Choices.CameraShapes.Of(shape)}"))),
            Card(camera, "record.camera.mirrored", Binder.Switch(Key.CameraIsMirrored), "studio.recording.camera.mirrored.note"),
        ];
        Binder.Follow(
            () =>
            {
                foreach (var row in rows) row.IsEnabled = Preferences.Get(Key.ShowsCamera);
            },
            Key.ShowsCamera);
        AddRefusal("studio.recording.camera.denied", Key.ShowsCamera, Consent.Camera);

        Card("record.pointer", "\uE8B0", Binder.Switch(Key.RecordsPointer));
        Card("record.clicks", "\uE962", Binder.Switch(Key.ShowsClicks), "studio.recording.clicks.note");
        var keys = Card(
            "record.keys", "\uE765",
            Binder.Choice(Key.ShownKeys, Choices.ShownKeys.All, shown => T($"record.keys.{Choices.ShownKeys.Of(shown)}")));
        Binder.Follow(
            () => keys.Description = T($"studio.recording.keys.{Choices.ShownKeys.Of(Preferences.Get(Key.ShownKeys))}"), Key.ShownKeys);
    }

    private void AddReplay()
    {
        var replay = Group("replay", "\uE81C", Binder.Switch(Key.Replay), "studio.recording.replay.note");
        // It has nothing to do with the recordings above.
        replay.Expander.Margin = new Thickness(0, 24, 0, 0);
        var length = Card(replay, "studio.recording.replay.seconds", Binder.Choice(Key.ReplaySeconds, s_lengths, Seconds));
        Binder.Follow(() => length.IsEnabled = Preferences.Get(Key.Replay), Key.Replay);
    }

    // What Windows does not allow

    /// <summary>A card that is there only while it matters, with the way to change that.</summary>
    private void AddRefusal(string text, Setting<bool> setting, Consent consent)
    {
        var card = new SettingCard
        {
            Style = Look("CautionCardStyle"), Header = T(text), Glyph = "\uE7BA",
            Content = TextButton(T("studio.recording.openSettings"), consent.OpenSettings),
        };
        Add(card);
        _refusals.Add((card, setting, consent));
    }

    private void ShowRefusals()
    {
        foreach (var (card, setting, consent) in _refusals)
        {
            card.Visibility = Shown(Preferences.Get(setting) && Desk.Movies.IsDenied(consent));
        }
    }

    /// <summary>Whoever comes back may have connected something in the meantime, or allowed it.</summary>
    private void OnActivated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState == WindowActivationState.Deactivated) return;
        ShowRefusals();
        _devices.Look();
    }
}
