using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Controls;

/// <summary>Makes the small things that the windows consist of. How they look is in Styles.xaml.</summary>
internal static class Parts
{
    /// <summary>One for all places, so that it is read only once.</summary>
    private static BitmapImage? s_icon;

    /// <summary>A style by its key.</summary>
    public static Style Look(string key) => (Style)Application.Current.Resources[key];

    public static TextBlock Words(string text, string style = "NameStyle") => new() { Text = text, Style = Look(style) };

    public static FontIcon Sign(string glyph, string style = "SignStyle") => new() { Style = Look(style), Glyph = glyph };

    /// <summary>One that says by its color and shape what it means.</summary>
    public static FontIcon Sign(StatusSign sign) => new()
    {
        Style = Look(sign switch
        {
            StatusSign.Good => "GoodSignStyle",
            StatusSign.News => "NewsSignStyle",
            _ => "CautionSignStyle",
        }),
    };

    public static Button TextButton(string text, Action press, string? style = null)
    {
        var button = new Button { Content = text };
        if (style is not null) button.Style = Look(style);
        button.Click += (_, _) => press();
        return button;
    }

    /// <summary>A button that is only a sign. Its name shows as a tip.</summary>
    public static Button SignButton(string glyph, string name, Action press)
    {
        var button = TextButton("", press, "SubtleButtonStyle");
        button.Content = Sign(glyph, "SmallSignStyle");
        button.Padding = new Thickness(8);
        button.MinWidth = button.MinHeight = 32;
        AutomationProperties.SetName(button, name);
        ToolTipService.SetToolTip(button, name);
        return button;
    }

    /// <summary>Leads to a page in the browser.</summary>
    public static HyperlinkButton LinkButton(string text, string page)
    {
        var button = new HyperlinkButton { Content = Row(8, new TextBlock { Text = text }, Sign("\uE8A7", "SmallSignStyle")) };
        button.Click += (_, _) => Computer.Open(page);
        AutomationProperties.SetName(button, text);
        ToolTipService.SetToolTip(button, page);
        return button;
    }

    /// <summary>A rounded tile with a sign on it.</summary>
    public static Border SignTile(string glyph) => new()
    {
        Style = Look("SignTileStyle"), HorizontalAlignment = HorizontalAlignment.Center, Child = Sign(glyph, "TintedSignStyle"),
    };

    public static StackPanel Row(double spacing, params ReadOnlySpan<UIElement> parts) => Stack(Orientation.Horizontal, spacing, parts);

    public static StackPanel Column(double spacing, params ReadOnlySpan<UIElement> parts) => Stack(Orientation.Vertical, spacing, parts);

    /// <summary>One thing at the beginning and one at the end of a line, or below each other where there is no room for both.</summary>
    public static CardPanel Ends(UIElement start, UIElement end)
    {
        var panel = new CardPanel { IsFooter = true };
        panel.Children.Add(new Border());
        panel.Children.Add(start);
        panel.Children.Add(end);
        return panel;
    }

    /// <summary>The upper edge of a window, as high as the buttons in its corner.</summary>
    public static TitleBar Bar()
    {
        var bar = new TitleBar { Title = "Screenshot", IconSource = new ImageIconSource { ImageSource = Icon() } };
        bar.Resources["TitleBarCompactHeight"] = 48.0;
        return bar;
    }

    /// <summary>The sign of the app, which says nothing that is not next to it in words.</summary>
    /// <param name="size">In points.</param>
    public static Image Emblem(double size)
    {
        var emblem = new Image { Source = Icon(), Width = size, Height = size };
        AutomationProperties.SetAccessibilityView(emblem, AccessibilityView.Raw);
        return emblem;
    }

    /// <summary>A line that says what is wrong, with a sign before it.</summary>
    public static Grid Caution(string text)
    {
        var sign = Sign(StatusSign.Caution);
        sign.Margin = new Thickness(0, 2, 0, 0);
        sign.VerticalAlignment = VerticalAlignment.Top;
        var row = new Grid { ColumnSpacing = 8 };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition());
        row.Children.Add(sign);
        var words = Words(text);
        Grid.SetColumn(words, 1);
        row.Children.Add(words);
        return row;
    }

    /// <summary>The text for a key. Short, because nearly every line needs one.</summary>
    public static string T(string key) => Texts.Of(key);

    private static BitmapImage Icon() => s_icon ??= new BitmapImage(new Uri("ms-appx:///Assets/Icon.png"));

    private static StackPanel Stack(Orientation orientation, double spacing, ReadOnlySpan<UIElement> parts)
    {
        var stack = new StackPanel { Orientation = orientation, Spacing = spacing };
        foreach (var part in parts) stack.Children.Add(part);
        return stack;
    }
}

internal enum StatusSign
{
    Caution,
    Good,
    News,
}
