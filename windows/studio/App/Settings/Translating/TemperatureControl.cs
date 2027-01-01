using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>A slider from 0 to 2, unless the user leaves that to the app.</summary>
internal sealed partial class TemperatureControl : Compound, INamedControl
{
    /// <summary>Where the slider begins. Most services call this usual.</summary>
    private const double Usual = 1;

    /// <summary>The slider knows only whole numbers.</summary>
    private const double Steps = 10;

    private readonly ValueSlider _slider = new(0, 2 * Steps, count => FormattableString.Invariant($"{count / Steps:0.0}"));
    private readonly CheckBox _automatic = new() { Content = T("translation.automatic"), MinWidth = 0 };

    /// <summary>It changes because of the setting, so it must not change that in return.</summary>
    private bool _isShowing;

    public TemperatureControl()
    {
        _slider.Changed += () => Choose(Math.Round(_slider.Value) / Steps);
        _automatic.Checked += (_, _) => Choose(null);
        _automatic.Unchecked += (_, _) => Choose(Usual);
        var parts = new FlowPanel { Spacing = 16 };
        parts.Children.Add(_slider);
        parts.Children.Add(_automatic);
        Content = parts;
    }

    /// <summary>The user has chosen another one, or nothing to leave it to the app.</summary>
    public event Action<double?>? Chosen;

    void INamedControl.Introduce(string name, string description)
    {
        ((INamedControl)_slider).Introduce(name, description);
        AutomationProperties.SetHelpText(_automatic, name);
    }

    public void Show(double? temperature)
    {
        _isShowing = true;
        _automatic.IsChecked = temperature is null;
        _slider.Visibility = temperature is null ? Visibility.Collapsed : Visibility.Visible;
        _slider.Value = (temperature ?? Usual) * Steps;
        _isShowing = false;
    }

    private void Choose(double? temperature)
    {
        if (!_isShowing) Chosen?.Invoke(temperature);
    }
}
