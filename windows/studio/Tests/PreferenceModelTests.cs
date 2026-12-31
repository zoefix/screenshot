using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class PreferenceModelTests
{
    private readonly Bench _bench = new();
    private readonly List<string> _changed = [];

    public PreferenceModelTests() => _bench.Preferences.Changed += _changed.Add;

    private PreferenceModel Preferences => _bench.Preferences;

    [Fact]
    public void Begins_with_what_the_app_came_with()
    {
        Assert.Equal(OutputStyle.Transparent, Preferences.Get(Key.Style));
        Assert.True(Preferences.IsStandard(Key.CaptureKey));
    }

    [Fact]
    public void A_change_shows_at_once_and_goes_out_at_once()
    {
        Preferences.Set(Key.Style, OutputStyle.Backdrop);
        Assert.Equal(OutputStyle.Backdrop, Preferences.Get(Key.Style));
        Check.Same([new FromStudio.Change("style", "backdrop")], _bench.Take());
        Check.Same(["style"], _changed);
    }

    [Fact]
    public void What_is_not_different_is_no_change()
    {
        Preferences.Set(Key.ShowThumbnail, true);
        Preferences.Set(Key.CornerRadius, 16);
        Assert.Empty(_bench.Take());
        Assert.Empty(_changed);
    }

    [Fact]
    public void A_slider_goes_out_at_a_steady_pace_and_its_last_value_always_arrives()
    {
        for (var value = 17; value <= 41; value++)
        {
            Preferences.Set(Key.CornerRadius, value);
            Assert.Equal(value, Preferences.Get(Key.CornerRadius));
            _bench.Clock.Wait(4);
            Preferences.Tick();
        }
        Assert.Equal(25, _changed.Count);
        // One at once, and then one every 32 ms, which is the first step after the pace.
        Check.Same<object?>([17.0, 24.0, 32.0, 40.0], _bench.Take().Select(message => ((FromStudio.Change)message).Value));

        // Nobody moves it any more, but the settings have asked for a call.
        Assert.InRange(_bench.Alarm!.Value, TimeSpan.FromMilliseconds(1), PreferenceModel.Pace);
        _bench.Clock.Wait(30);
        Preferences.Tick();
        Check.Same([new FromStudio.Change("style.cornerRadius", 41.0)], _bench.Take());
    }

    [Fact]
    public void Whatever_waits_goes_out_before_the_end()
    {
        Preferences.Set(Key.CornerRadius, 20);
        Preferences.Set(Key.CornerRadius, 21);
        Preferences.Set(Key.CornerRadius, 22);
        Check.Same([new FromStudio.Change("style.cornerRadius", 20.0)], _bench.Take());
        Preferences.Flush();
        Check.Same([new FromStudio.Change("style.cornerRadius", 22.0)], _bench.Take());
        Preferences.Flush();
        Assert.Empty(_bench.Take());
    }

    [Fact]
    public void An_answer_to_an_earlier_change_does_not_move_the_slider_back()
    {
        Preferences.Set(Key.CornerRadius, 20);
        Preferences.Set(Key.CornerRadius, 30);
        _changed.Clear();
        _bench.Confirm(Key.CornerRadius, 20.0);
        Assert.Equal(30, Preferences.Get(Key.CornerRadius));
        Assert.Empty(_changed);
        Preferences.Flush();
        _bench.Confirm(Key.CornerRadius, 30.0);
        Assert.Equal(30, Preferences.Get(Key.CornerRadius));
        // From now on the other program may say something else.
        _bench.Confirm(Key.CornerRadius, 12.0);
        Assert.Equal(12, Preferences.Get(Key.CornerRadius));
        Check.Same(["style.cornerRadius"], _changed);
    }

    [Fact]
    public void What_nobody_confirms_was_refused()
    {
        _bench.Confirm(Key.LaunchAtLogin, false);
        Preferences.Set(Key.LaunchAtLogin, true);
        _changed.Clear();
        _bench.Clock.Wait(1900);
        Preferences.Tick();
        Assert.True(Preferences.Get(Key.LaunchAtLogin));
        _bench.Clock.Wait(200);
        Preferences.Tick();
        Assert.False(Preferences.Get(Key.LaunchAtLogin));
        Check.Same(["launchAtLogin"], _changed);
    }

    [Fact]
    public void Shows_what_somebody_else_has_changed()
    {
        _bench.Confirm(Key.Format, "webp");
        Assert.Equal(ImageFormat.Webp, Preferences.Get(Key.Format));
        _bench.Confirm(Key.Format, "webp");
        Check.Same(["output.format"], _changed);
        Assert.Empty(_bench.Take());
    }

    [Fact]
    public void Nothing_stands_for_what_the_app_came_with()
    {
        _bench.Confirm(Key.CaptureKey, "ctrl+alt+65");
        Assert.False(Preferences.IsStandard(Key.CaptureKey));
        Preferences.Reset(Key.CaptureKey);
        Assert.Equal(Key.CaptureKey.Standard, Preferences.Get(Key.CaptureKey));
        Check.Same([new FromStudio.Change("shortcut.capture", null)], _bench.Take());
    }

    /// <summary>The other program takes nothing for the usual key, so there has to be another way to say that there is none.</summary>
    [Fact]
    public void To_have_no_hot_key_takes_one_that_does_nothing()
    {
        Preferences.Set(Key.CaptureKey, null);
        Assert.Null(Preferences.Get(Key.CaptureKey));
        Check.Same([new FromStudio.Change("shortcut.capture", "1")], _bench.Take());
        Assert.True(HotKey.TryParse(HotKey.None, out var key));
        Assert.False(key.IsUsable);
        // The other program finds that it is unusable, and says so.
        _bench.Confirm(Key.CaptureKey, null);
        Assert.Null(Preferences.Get(Key.CaptureKey));

        _bench.Confirm(Key.WindowKey, "ctrl+alt+65");
        Preferences.Set(Key.WindowKey, null);
        Check.Same([new FromStudio.Change("shortcut.window", null)], _bench.Take());
    }
}
