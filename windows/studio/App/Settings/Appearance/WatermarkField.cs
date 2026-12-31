using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Appearance;

/// <summary>The line of text on the backdrop. It is there as soon as it is typed.</summary>
internal sealed partial class WatermarkField : Compound, INamedControl
{
    private readonly PreferenceModel _preferences;
    private readonly TextBox _field = new() { Width = 260, PlaceholderText = T("studio.style.watermark.prompt") };

    /// <summary>Whether the keyboard is in the field, which must not change by itself then.</summary>
    private bool _isTyping;

    public WatermarkField(PreferenceModel preferences)
    {
        _preferences = preferences;
        // The field is not cut off meanwhile: a word may take more letters until it is finished.
        _field.TextChanged += (_, _) => _preferences.Set(Key.Watermark, Characters.First(_field.Text, Watermark.Longest));
        _field.GotFocus += (_, _) => _isTyping = true;
        _field.LostFocus += (_, _) =>
        {
            _isTyping = false;
            Show();
        };
        Content = _field;
    }

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetName(_field, name);
        AutomationProperties.SetHelpText(_field, description);
    }

    public void Show()
    {
        var text = _preferences.Get(Key.Watermark);
        if (!_isTyping && _field.Text != text) _field.Text = text;
    }
}
