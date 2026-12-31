using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class HotKeyTests
{
    [Theory]
    [InlineData("ctrl+shift+49", Modifiers.Control | Modifiers.Shift, 49)]
    [InlineData("ctrl+alt+shift+win+65", Modifiers.Control | Modifiers.Alt | Modifiers.Shift | Modifiers.Windows, 65)]
    [InlineData("44", Modifiers.None, 44)]
    public void Is_written_the_way_the_other_program_reads_it(string text, Modifiers modifiers, int key)
    {
        Assert.True(HotKey.TryParse(text, out var parsed));
        Assert.Equal(new HotKey(modifiers, (ushort)key), parsed);
        Assert.Equal(text, parsed.ToString());
    }

    [Theory]
    [InlineData("")]
    [InlineData(null)]
    [InlineData("ctrl+")]
    [InlineData("ctrl+0")]
    [InlineData("ctrl+255")]
    [InlineData("cmd+49")]
    [InlineData("ctrl+A")]
    [InlineData("ctrl+-5")]
    [InlineData("ctrl+ 49")]
    [InlineData("99999999999")]
    public void Nonsense_is_no_hot_key(string? text) => Assert.False(HotKey.TryParse(text, out _));

    [Theory]
    [InlineData(Modifiers.None, 0x41, false)]
    [InlineData(Modifiers.Shift, 0x41, false)]
    [InlineData(Modifiers.Control, 0x41, true)]
    [InlineData(Modifiers.None, 0x70, true)]
    [InlineData(Modifiers.None, 0x87, true)]
    [InlineData(Modifiers.None, 0x88, false)]
    [InlineData(Modifiers.None, 0x2C, true)]
    public void Does_not_swallow_normal_typing(Modifiers modifiers, int key, bool isUsable) =>
        Assert.Equal(isUsable, new HotKey(modifiers, (ushort)key).IsUsable);
}

public sealed class KeyNamesTests
{
    /// <summary>What a German keyboard types there.</summary>
    private static char? German(ushort key) => key switch
    {
        0xBA => 'ü',
        0xDE => 'ä',
        0xE2 => '<',
        _ => null,
    };

    [Theory]
    [InlineData("ctrl+shift+49", "Ctrl Shift 1")]
    [InlineData("ctrl+alt+shift+win+81", "Ctrl Alt Shift Win Q")]
    [InlineData("44", "PrtScn")]
    [InlineData("123", "F12")]
    [InlineData("ctrl+37", "Ctrl ←")]
    [InlineData("alt+100", "Alt Num_4")]
    [InlineData("ctrl+186", "Ctrl Ü")]
    [InlineData("ctrl+226", "Ctrl <")]
    [InlineData("ctrl+250", "Ctrl #250")]
    public void Every_key_has_the_name_that_is_written_on_it(string text, string names)
    {
        Assert.True(HotKey.TryParse(text, out var key));
        Assert.Equal(names, string.Join(' ', KeyNames.Of(key, German).Select(name => name.Replace(' ', '_'))));
    }
}

public sealed class KeyRulesTests
{
    [Theory]
    [InlineData("shift+65", Refusal.Typing)]
    [InlineData("65", Refusal.Typing)]
    [InlineData("44", Refusal.PrintScreen)]
    [InlineData("ctrl+44", Refusal.None)]
    [InlineData("123", Refusal.System)]
    [InlineData("122", Refusal.None)]
    [InlineData("alt+9", Refusal.System)]
    [InlineData("alt+115", Refusal.System)]
    [InlineData("ctrl+shift+27", Refusal.System)]
    [InlineData("ctrl+alt+46", Refusal.System)]
    [InlineData("win+76", Refusal.System)]
    [InlineData("ctrl+67", Refusal.Editing)]
    [InlineData("ctrl+shift+67", Refusal.None)]
    [InlineData("ctrl+shift+49", Refusal.None)]
    public void Says_what_is_wrong_with_a_key(string text, Refusal refusal)
    {
        Assert.True(HotKey.TryParse(text, out var key));
        Assert.Equal(refusal, KeyRules.Check(key));
    }

    [Fact]
    public void Every_refusal_has_a_reason() =>
        Assert.All(Enum.GetValues<Refusal>(), refusal => Assert.Equal(refusal == Refusal.None, refusal.Text() is null));
}

public sealed class KeyConflictsTests
{
    private const string Shared = "ctrl+alt+65";

    private readonly Bench _bench = new();

    private string? Other(HotKeySlot slot) => KeyConflicts.Of(_bench.Preferences).Other(slot);

    [Fact]
    public void At_first_nothing_collides() => Assert.All(HotKeySlots.All, slot => Assert.Null(Other(slot)));

    [Fact]
    public void Both_know_of_each_other()
    {
        _bench.Confirm(Key.WindowKey, Shared);
        _bench.Confirm(Key.DelayedKey, Shared);
        Assert.Equal(HotKeySlot.Delayed.Title(), Other(HotKeySlot.Window));
        Assert.Equal(HotKeySlot.Window.Title(), Other(HotKeySlot.Delayed));
        Assert.Null(Other(HotKeySlot.Capture));
    }

    [Fact]
    public void Print_Screen_belongs_to_the_switch_while_that_is_on()
    {
        _bench.Confirm(Key.ScreenKey, "44");
        Assert.Null(Other(HotKeySlot.Screen));
        _bench.Confirm(Key.ReplaceSystemKeys, true);
        Assert.Equal("studio.shortcuts.replace", Other(HotKeySlot.Screen));
    }

    [Fact]
    public void All_of_them_go_back_together()
    {
        Assert.True(HotKeySlots.AreStandard(_bench.Preferences));
        _bench.Confirm(Key.WindowKey, Shared);
        _bench.Confirm(Key.CaptureKey, null);
        Assert.False(HotKeySlots.AreStandard(_bench.Preferences));
        HotKeySlots.Restore(_bench.Preferences);
        Assert.True(HotKeySlots.AreStandard(_bench.Preferences));
        Check.Same(
            [new FromStudio.Change("shortcut.capture", null), new FromStudio.Change("shortcut.window", null)],
            _bench.Take().Order(s_byName));
    }

    private static readonly IComparer<FromStudio> s_byName =
        Comparer<FromStudio>.Create((one, other) => string.CompareOrdinal(((FromStudio.Change)one).Name, ((FromStudio.Change)other).Name));
}

public sealed class KeyRecorderTests
{
    private readonly List<string> _log = [];
    private readonly KeyRecorder _recorder;

    public KeyRecorderTests() => _recorder = new KeyRecorder(
        isPaused => _log.Add(isPaused ? "pause" : "go on"), (slot, key) => _log.Add($"{slot}: {key?.ToString() ?? "none"}"));

    [Fact]
    public void The_others_rest_meanwhile()
    {
        _recorder.Start(HotKeySlot.Window);
        Check.Same(["pause"], _log);
        Assert.True(_recorder.Press(new HotKey(Modifiers.Control | Modifiers.Alt, 'W')));
        // The new one is known before the old one could work again.
        Check.Same(["pause", "Window: ctrl+alt+87", "go on"], _log);
        Assert.Null(_recorder.Slot);
    }

    [Fact]
    public void Escape_keeps_the_old_one()
    {
        _recorder.Start(HotKeySlot.Capture);
        Assert.True(_recorder.Press(new HotKey(Modifiers.None, 0x1B)));
        Check.Same(["pause", "go on"], _log);
    }

    [Theory]
    [InlineData(0x08)]
    [InlineData(0x2E)]
    public void Delete_clears(int key)
    {
        _recorder.Start(HotKeySlot.Capture);
        Assert.True(_recorder.Press(new HotKey(Modifiers.None, (ushort)key)));
        Check.Same(["pause", "Capture: none", "go on"], _log);
    }

    [Fact]
    public void What_cannot_be_used_is_refused_and_the_next_one_may_be_better()
    {
        _recorder.Start(HotKeySlot.Screen);
        Assert.True(_recorder.Press(new HotKey(Modifiers.Shift, 'A')));
        Assert.Equal(Refusal.Typing, _recorder.Refusal);
        Assert.Equal(HotKeySlot.Screen, _recorder.Slot);
        Assert.True(_recorder.Press(new HotKey(Modifiers.None, 0x74)));
        Assert.Equal(Refusal.None, _recorder.Refusal);
        Check.Same(["pause", "Screen: 116", "go on"], _log);
    }

    [Theory]
    [InlineData(Modifiers.None)]
    [InlineData(Modifiers.Shift)]
    public void Tab_moves_on(Modifiers modifiers)
    {
        _recorder.Start(HotKeySlot.Screen);
        Assert.False(_recorder.Press(new HotKey(modifiers, 0x09)));
        Assert.Null(_recorder.Slot);
        Check.Same(["pause", "go on"], _log);
    }

    [Fact]
    public void Going_from_one_to_the_other_pauses_once()
    {
        _recorder.Start(HotKeySlot.Capture);
        _recorder.Start(HotKeySlot.Window);
        _recorder.Start(HotKeySlot.Window);
        Assert.Equal(HotKeySlot.Window, _recorder.Slot);
        _recorder.Stop();
        _recorder.Stop();
        Check.Same(["pause", "go on"], _log);
    }

    [Fact]
    public void Nothing_is_recorded_unless_somebody_wants_it()
    {
        Assert.False(_recorder.Press(new HotKey(Modifiers.Control, 'A')));
        _recorder.Hold(Modifiers.Control);
        Assert.Equal(Modifiers.None, _recorder.Held);
        Assert.Empty(_log);
    }

    [Fact]
    public void Shows_what_is_held_down()
    {
        var count = 0;
        _recorder.Start(HotKeySlot.Capture);
        _recorder.Changed += () => count++;
        _recorder.Hold(Modifiers.Control);
        _recorder.Hold(Modifiers.Control);
        _recorder.Hold(Modifiers.Control | Modifiers.Shift);
        Assert.Equal(2, count);
        Assert.Equal(Modifiers.Control | Modifiers.Shift, _recorder.Held);
    }
}
