using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>Leads to the capture before or after the one that is shown large. It may lie on the picture, so it has a plate of its own.</summary>
internal sealed partial class StepButton : Compound
{
    private readonly Button _button;

    public StepButton(string glyph, HorizontalAlignment side, Action press)
    {
        _button = SignButton(glyph, "", press);
        _button.Content = Sign(glyph, "ToolSignStyle");
        (_button.Width, _button.Height, _button.CornerRadius) = (38, 38, new CornerRadius(19));
        // The arrow keys do the same.
        _button.IsTabStop = false;
        Content = new Border { Style = Look("FloatingStyle"), CornerRadius = new CornerRadius(20), Child = _button };
        (HorizontalAlignment, VerticalAlignment, Margin) = (side, VerticalAlignment.Center, new Thickness(12));
        Visibility = Visibility.Collapsed;
    }

    /// <param name="name">In the language that it is now.</param>
    public void Introduce(string name)
    {
        AutomationProperties.SetName(_button, name);
        ToolTipService.SetToolTip(_button, name);
    }
}
