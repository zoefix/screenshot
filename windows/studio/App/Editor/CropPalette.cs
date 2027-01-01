using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>Takes the place of the tools while somebody crops: the proportions, the size of what is left, and the ways out.</summary>
internal sealed partial class CropPalette : Compound
{
    private readonly Border _above = new() { Style = Look("FloatingStyle"), Padding = new Thickness(4) };
    private readonly Border _below = new() { Style = Look("FloatingStyle"), Padding = new Thickness(6) };
    private readonly StackPanel _ways = Row(8);
    private readonly TextBlock _size = Words("", "NumberStyle");
    private ChoiceRow _ratios = new();

    public CropPalette()
    {
        (_above.HorizontalAlignment, _below.HorizontalAlignment) = (HorizontalAlignment.Center, HorizontalAlignment.Center);
        (_size.MinWidth, _size.TextAlignment, _size.Margin) = (96, TextAlignment.Center, new Thickness(8, 0, 8, 0));
        _below.Child = _ways;
        Content = Column(8, _above, _below);
        (HorizontalAlignment, Visibility) = (HorizontalAlignment.Center, Visibility.Collapsed);
    }

    /// <summary>Somebody wants these proportions. Gets one of <see cref="CropRatios.All"/>.</summary>
    public event Action<string>? RatioChosen;

    /// <summary>Somebody wants everything back.</summary>
    public event Action? ResetWanted;

    /// <summary>Somebody has finished. Gets whether what is left counts.</summary>
    public event Action<bool>? Ended;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        AutomationProperties.SetName(this, T("editor.crop"));
        var chosen = _ratios.Index;
        _ratios = new ChoiceRow { ColumnSpacing = 2 };
        ((INamedControl)_ratios).Introduce(T("editor.crop"), "");
        foreach (var ratio in CropRatios.All) _ratios.Add(CropRatios.Label(ratio, T), Look("SegmentStyle"));
        foreach (var button in _ratios.Buttons)
        {
            (button.MinWidth, button.Padding, button.AllowFocusOnInteraction) = (48, new Thickness(10, 4, 10, 5), false);
        }
        _ratios.Index = chosen;
        _ratios.Chosen += index => RatioChosen?.Invoke(CropRatios.All[index]);
        _above.Child = _ratios;

        _ways.Children.Clear();
        _ways.Children.Add(_size);
        _ways.Children.Add(Way("editor.crop.reset", () => ResetWanted?.Invoke()));
        _ways.Children.Add(Way("action.cancel", () => Ended?.Invoke(false)));
        _ways.Children.Add(Way("editor.crop.apply", () => Ended?.Invoke(true), "AccentButtonStyle"));
    }

    /// <param name="crop">Null while nobody is cropping.</param>
    public void Show(EditorCrop? crop)
    {
        Visibility = crop is null ? Visibility.Collapsed : Visibility.Visible;
        if (crop is null) return;
        _ratios.Index = CropRatios.All.TakeWhile(ratio => ratio != crop.Ratio).Count();
        _size.Text = FormattableString.Invariant($"{crop.Width} × {crop.Height}");
    }

    private static Button Way(string name, Action press, string? style = null)
    {
        var button = TextButton(T(name), press, style);
        // The keys go on with the image.
        button.AllowFocusOnInteraction = false;
        return button;
    }
}
