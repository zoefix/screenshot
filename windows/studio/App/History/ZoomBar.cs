using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

internal enum ZoomChange
{
    In,
    Out,

    /// <summary>Between the size on the screen and everything at once.</summary>
    Between,
}

/// <summary>How large a capture is shown, in a corner of the window.</summary>
internal sealed partial class ZoomBar : Compound
{
    private readonly Button _out;
    private readonly Button _in;
    private readonly Button _size;
    private readonly TextBlock _reading = Words("", "NumberStyle");

    public ZoomBar()
    {
        _out = SignButton("\uE71F", "", () => Changed?.Invoke(ZoomChange.Out));
        _in = SignButton("\uE8A3", "", () => Changed?.Invoke(ZoomChange.In));
        _size = TextButton("", () => Changed?.Invoke(ZoomChange.Between), "SubtleButtonStyle");
        _reading.TextAlignment = TextAlignment.Center;
        (_size.Content, _size.MinWidth, _size.Padding) = (_reading, 60, new Thickness(6, 5, 6, 6));
        Content = new Border { Style = Look("FloatingStyle"), Padding = new Thickness(3), Child = Row(2, _out, _size, _in) };
        (HorizontalAlignment, VerticalAlignment, Margin) = (HorizontalAlignment.Right, VerticalAlignment.Bottom, new Thickness(16));
        Visibility = Visibility.Collapsed;
    }

    public event Action<ZoomChange>? Changed;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        Label(_out, $"{T("editor.zoom.out")} (Ctrl+-)");
        Label(_in, $"{T("editor.zoom.in")} (Ctrl++)");
        Label(_size, $"{T("studio.menu.actualSize")} (Ctrl+0)\n{T("editor.zoom.fit")} (Ctrl+9)");
    }

    /// <param name="size">Compared with the size on the screen.</param>
    public void Show(double size, bool canShrink, bool canGrow)
    {
        _reading.Text = FormattableString.Invariant($"{Math.Round(size * 100)}%");
        AutomationProperties.SetItemStatus(_size, _reading.Text);
        (_out.IsEnabled, _in.IsEnabled) = (canShrink, canGrow);
    }

    private static void Label(Button button, string name)
    {
        AutomationProperties.SetName(button, name);
        ToolTipService.SetToolTip(button, name);
    }
}
