using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>Shows a hot key. Press it, then the new keys.</summary>
internal sealed partial class KeyField : Compound, INamedControl
{
    private readonly KeyRecorder _recorder;
    private readonly PreferenceModel _preferences;
    private readonly HotKeySlot _slot;
    private readonly Button _keys;
    private readonly Button _clear;
    private string _name = "";
    private bool _wasRecording;

    /// <summary>It was this field that has begun to record, and not another one for the same keys.</summary>
    private bool _hasBegun;

    public KeyField(KeyRecorder recorder, PreferenceModel preferences, HotKeySlot slot)
    {
        (_recorder, _preferences, _slot) = (recorder, preferences, slot);
        _keys = new Button { MinWidth = 128, MinHeight = 40, Padding = new Thickness(6, 5, 6, 5) };
        _keys.Click += (_, _) =>
        {
            _hasBegun = !IsRecording;
            if (IsRecording) _recorder.Stop();
            else _recorder.Start(_slot);
        };
        _keys.LostFocus += (_, _) =>
        {
            // The keyboard went somewhere else, so whatever is pressed now is not meant for this.
            if (IsRecording) _recorder.Stop();
        };
        _clear = SignButton("\uE711", T("studio.shortcuts.clear"), () =>
        {
            _preferences.Set(_slot.Setting(), null);
            _keys.Focus(FocusState.Programmatic);
        });
        Content = Row(4, _clear, _keys);
        Loaded += (_, _) =>
        {
            _recorder.Changed += Show;
            Show();
        };
        Unloaded += (_, _) =>
        {
            _recorder.Changed -= Show;
            if (IsRecording && _hasBegun) _recorder.Stop();
        };
        Show();
    }

    private bool IsRecording => _recorder.Slot == _slot;

    void INamedControl.Introduce(string name, string description)
    {
        _name = name;
        AutomationProperties.SetHelpText(_keys, T("studio.shortcuts.hint"));
        Show();
    }

    /// <summary>The keys have changed, or how far recording has come.</summary>
    internal void Show()
    {
        var key = _preferences.Get(_slot.Setting());
        var names = key is { } set ? Input.Names(set) : [];
        var text = names.Count > 0 ? KeyCaps.Spoken(names) : T("studio.shortcuts.none");
        if (IsRecording)
        {
            text = T("studio.shortcuts.press");
            var held = KeyNames.Of(_recorder.Held);
            _keys.Content = Words(held.Count > 0 ? KeyCaps.Spoken([.. held, "…"]) : text);
        }
        else
        {
            _keys.Content = names.Count > 0 ? KeyCaps.Of(names) : Words(text, "ReadingStyle");
        }
        // The accent color says that the keyboard is being listened to.
        _keys.Style = IsRecording ? Look("AccentButtonStyle") : null;
        AutomationProperties.SetName(_keys, $"{_name}: {text}");
        _clear.Visibility = key is not null && !IsRecording ? Visibility.Visible : Visibility.Collapsed;
        if (_wasRecording != IsRecording)
        {
            _wasRecording = IsRecording;
            Speaker.Say(_keys, text);
        }
    }
}
