using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>A slider for whole numbers that shows its value before it.</summary>
internal sealed partial class ValueSlider : Compound, INamedControl
{
    private readonly TextBlock _reading = Words("", "NumberStyle");
    private readonly Slider _slider;
    private readonly Func<int, string> _describe;

    /// <param name="describe">The value as the user reads it.</param>
    internal ValueSlider(double least, double most, Func<int, string> describe)
    {
        _describe = describe;
        AutomationProperties.SetAccessibilityView(_reading, AccessibilityView.Raw);
        // As wide as the longest one, so that the slider stays where it is.
        _reading.MinWidth = 48;
        _slider = new Slider
        {
            Minimum = least, Maximum = most, StepFrequency = 1, SmallChange = 1, LargeChange = 5, Width = 200,
            IsThumbToolTipEnabled = false, VerticalAlignment = VerticalAlignment.Center,
        };
        _slider.ValueChanged += (_, _) =>
        {
            ShowValue();
            Changed?.Invoke();
        };
        ShowValue();
        Content = Row(12, _reading, _slider);
    }

    internal event Action? Changed;

    internal double Value
    {
        get => _slider.Value;
        set => _slider.Value = value;
    }

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetName(_slider, name);
        AutomationProperties.SetHelpText(_slider, description);
    }

    private void ShowValue()
    {
        var text = _describe((int)Math.Round(_slider.Value));
        _reading.Text = text;
        // The number alone says nothing about what it counts.
        AutomationProperties.SetItemStatus(_slider, text);
    }
}
