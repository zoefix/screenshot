using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Screenshot.Studio.Desktop;

namespace Screenshot.Studio.Controls;

/// <summary>One setting: what it is, and at the end of the line the control that changes it.</summary>
public sealed partial class SettingCard : ContentControl
{
    public static readonly DependencyProperty HeaderProperty = DependencyProperty.Register(
        nameof(Header), typeof(string), typeof(SettingCard), new PropertyMetadata("", (card, _) => ((SettingCard)card).Introduce()));

    public static readonly DependencyProperty DescriptionProperty = DependencyProperty.Register(
        nameof(Description), typeof(string), typeof(SettingCard),
        new PropertyMetadata("", (card, _) => ((SettingCard)card).HideEmptyParts()));

    public static readonly DependencyProperty CautionProperty = DependencyProperty.Register(
        nameof(Caution), typeof(string), typeof(SettingCard), new PropertyMetadata("", (card, _) => ((SettingCard)card).HideEmptyParts()));

    public static readonly DependencyProperty GlyphProperty = DependencyProperty.Register(
        nameof(Glyph), typeof(string), typeof(SettingCard), new PropertyMetadata("", (card, _) => ((SettingCard)card).HideEmptyParts()));

    public static readonly DependencyProperty GlyphBrushProperty = DependencyProperty.Register(
        nameof(GlyphBrush), typeof(Brush), typeof(SettingCard), new PropertyMetadata(null));

    public static readonly DependencyProperty DescriptionVisibilityProperty = DependencyProperty.Register(
        nameof(DescriptionVisibility), typeof(Visibility), typeof(SettingCard), new PropertyMetadata(Visibility.Collapsed));

    public static readonly DependencyProperty CautionVisibilityProperty = DependencyProperty.Register(
        nameof(CautionVisibility), typeof(Visibility), typeof(SettingCard), new PropertyMetadata(Visibility.Collapsed));

    public static readonly DependencyProperty GlyphVisibilityProperty = DependencyProperty.Register(
        nameof(GlyphVisibility), typeof(Visibility), typeof(SettingCard), new PropertyMetadata(Visibility.Collapsed));

    private static readonly TimeSpan s_moment = TimeSpan.FromSeconds(1.4);
    private static readonly TimeSpan s_fade = TimeSpan.FromSeconds(0.2);

    private Border? _ring;
    private Storyboard? _flash;

    public SettingCard()
    {
        IsEnabledChanged += (_, _) => ShowState();
    }

    public string Header
    {
        get => (string)GetValue(HeaderProperty);
        set => SetValue(HeaderProperty, value);
    }

    public string Description
    {
        get => (string)GetValue(DescriptionProperty);
        set => SetValue(DescriptionProperty, value);
    }

    /// <summary>What is wrong with the setting right now, if anything is.</summary>
    public string Caution
    {
        get => (string)GetValue(CautionProperty);
        set => SetValue(CautionProperty, value);
    }

    /// <summary>A character of Segoe Fluent Icons that Segoe MDL2 Assets has as well, for Windows 10.</summary>
    public string Glyph
    {
        get => (string)GetValue(GlyphProperty);
        set => SetValue(GlyphProperty, value);
    }

    /// <summary>The color of the sign, which the styles set.</summary>
    public Brush? GlyphBrush
    {
        get => (Brush?)GetValue(GlyphBrushProperty);
        set => SetValue(GlyphBrushProperty, value);
    }

    public Visibility DescriptionVisibility
    {
        get => (Visibility)GetValue(DescriptionVisibilityProperty);
        private set => SetValue(DescriptionVisibilityProperty, value);
    }

    public Visibility CautionVisibility
    {
        get => (Visibility)GetValue(CautionVisibilityProperty);
        private set => SetValue(CautionVisibilityProperty, value);
    }

    public Visibility GlyphVisibility
    {
        get => (Visibility)GetValue(GlyphVisibilityProperty);
        private set => SetValue(GlyphVisibilityProperty, value);
    }

    /// <summary>Shows where the card is, for a moment.</summary>
    internal void Flash()
    {
        ApplyTemplate();
        if (_ring is null) return;
        var fade = new DoubleAnimationUsingKeyFrames();
        foreach (var (time, opacity) in new[] { (s_fade, 1.0), (s_fade + s_moment, 1.0), (s_fade + s_moment + s_fade, 0.0) })
        {
            fade.KeyFrames.Add(Frame(KeyTime.FromTimeSpan(time), opacity));
        }
        Storyboard.SetTarget(fade, _ring);
        Storyboard.SetTargetProperty(fade, "Opacity");
        _flash?.Stop();
        _flash = new Storyboard { Children = { fade } };
        _flash.Begin();
    }

    private static DoubleKeyFrame Frame(KeyTime time, double opacity) => Motion.IsCalm
        ? new DiscreteDoubleKeyFrame { KeyTime = time, Value = opacity }
        : new LinearDoubleKeyFrame { KeyTime = time, Value = opacity };

    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        _ring = GetTemplateChild("Ring") as Border;
        ShowState();
    }

    protected override void OnContentChanged(object oldContent, object newContent)
    {
        base.OnContentChanged(oldContent, newContent);
        Introduce();
    }

    private void ShowState() => VisualStateManager.GoToState(this, IsEnabled ? "Normal" : "Disabled", false);

    /// <summary>Tells screen readers what the control is for.</summary>
    private void Introduce()
    {
        switch (Content)
        {
            case INamedControl named:
                named.Introduce(Header, Description);
                break;
            // A button says by itself what it does.
            case ButtonBase button:
                AutomationProperties.SetHelpText(button, Header);
                break;
            case Control control:
                AutomationProperties.SetName(control, Header);
                AutomationProperties.SetHelpText(control, Description);
                break;
        }
    }

    private void HideEmptyParts()
    {
        DescriptionVisibility = Description.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        CautionVisibility = Caution.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        GlyphVisibility = Glyph.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        Introduce();
    }
}
