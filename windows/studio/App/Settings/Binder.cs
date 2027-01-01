using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Settings;

/// <summary>Connects controls with settings: a control always shows what the setting is, whoever changes which of them.</summary>
internal sealed partial class Binder : IDisposable
{
    private readonly PreferenceModel _preferences;
    private readonly List<(string Name, Action Show)> _shown = [];

    public Binder(PreferenceModel preferences)
    {
        _preferences = preferences;
        preferences.Changed += OnChanged;
    }

    /// <summary>A control changes because of a setting, so it must not change the setting in return.</summary>
    public bool IsShowing { get; private set; }

    /// <summary>Does something now, and again whenever one of the settings has changed.</summary>
    public void Follow(Action show, params ReadOnlySpan<Setting> settings)
    {
        foreach (var setting in settings) _shown.Add((setting.Name, show));
        Show(show);
    }

    public SettingSwitch Switch(Setting<bool> setting)
    {
        var control = new SettingSwitch();
        Follow(() => control.IsOn = _preferences.Get(setting), setting);
        control.Changed += () => Take(setting, control.IsOn);
        return control;
    }

    /// <param name="factor">What the setting is multiplied with to show it.</param>
    public ValueSlider Slider(Setting<double> setting, double least, double most, Func<int, string> describe, double factor = 1)
    {
        var control = new ValueSlider(least, most, describe);
        Follow(() => control.Value = _preferences.Get(setting) * factor, setting);
        control.Changed += () => Take(setting, Math.Round(control.Value) / factor);
        return control;
    }

    /// <summary>All choices next to each other.</summary>
    /// <param name="text">What people read for each choice.</param>
    public ChoiceRow Segments<T>(Setting<T> setting, IReadOnlyList<T> choices, Func<T, string> text)
        where T : struct, Enum
    {
        var control = new ChoiceRow { Style = Parts.Look("SegmentTrackStyle") };
        foreach (var choice in choices) control.Add(text(choice), Parts.Look("SegmentStyle"));
        Follow(() => control.Index = choices.TakeWhile(choice => !choice.Equals(_preferences.Get(setting))).Count(), setting);
        control.Chosen += index => Take(setting, choices[index]);
        return control;
    }

    /// <param name="text">What people read for each choice.</param>
    public ComboBox Choice<T>(Setting<T> setting, IReadOnlyList<T> choices, Func<T, string> text)
    {
        var list = new ChoiceList<T>(text);
        Follow(
            () =>
            {
                var value = _preferences.Get(setting);
                // One that is not on offer, set by hand, still has to show up.
                list.Show(choices.Contains(value) ? choices : [.. choices.Append(value).Order()], value);
            },
            setting);
        list.Chosen += value => Take(setting, value);
        return list.Control;
    }

    public void Dispose() => _preferences.Changed -= OnChanged;

    /// <summary>The user has changed a control.</summary>
    public void Take<T>(Setting<T> setting, T value)
    {
        if (!IsShowing) _preferences.Set(setting, value);
    }

    /// <summary>Lets controls show something. Whatever they say meanwhile does not come from the user.</summary>
    public void Show(Action show)
    {
        var wasShowing = IsShowing;
        IsShowing = true;
        try
        {
            show();
        }
        finally
        {
            IsShowing = wasShowing;
        }
    }

    private void OnChanged(string name)
    {
        // A list, because what happens may add more.
        foreach (var show in _shown.Where(one => one.Name == name).Select(one => one.Show).Distinct().ToList()) Show(show);
    }
}
