using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Screenshot.Studio.Pictures;

/// <summary>Looks through everything in a window for texts that do not fit and for controls that a screen reader has no name for.</summary>
internal static class Inspector
{
    /// <summary>In points. Letters are rounded to pixels, and nobody sees that little.</summary>
    private const double Tolerance = 1;

    /// <summary>What is wrong, one line each.</summary>
    /// <param name="root">Everything in the window.</param>
    public static List<string> Inspect(FrameworkElement root)
    {
        List<string> problems = [];
        Visit(root, new Rect(0, 0, root.ActualWidth, root.ActualHeight));
        return problems;

        // The room is what shows of everything around an element. What is outside of it only because somebody can scroll does not count.
        void Visit(DependencyObject parent, Rect room)
        {
            for (var index = 0; index < VisualTreeHelper.GetChildrenCount(parent); index++)
            {
                var found = VisualTreeHelper.GetChild(parent, index);
                if (found is not UIElement { Visibility: Visibility.Visible, Opacity: > 0 } child) continue;
                if (child is TextBlock text && Problem(text, root, room) is { } problem)
                {
                    problems.Add($"{problem}: “{Shortened(text.Text)}”");
                }
                if (child is Control { IsTabStop: true, IsEnabled: true } control && NameOf(control).Length == 0)
                {
                    problems.Add($"no name: {control.GetType().Name} in {Whereabouts(control)}");
                }
                // Compiled as native code, the program knows it only by its name.
                Visit(child, child is FrameworkElement { Name: "ScrollContentPresenter" } scroller ? Scrollable(scroller, root, room) : room);
            }
        }
    }

    private static string? Problem(TextBlock text, UIElement root, Rect room)
    {
        if (text.Text.Length == 0 || text.ActualWidth == 0) return null;
        if (text.IsTextTrimmed) return "cut off with dots";
        var needed = Needed(text);
        // What has several lines would only get one more.
        var isTooWide = text.TextWrapping == TextWrapping.NoWrap && needed.Width > text.ActualWidth + Tolerance;
        if (isTooWide || needed.Height > text.ActualHeight + Tolerance)
        {
            return FormattableString.Invariant(
                $"cut off ({text.ActualWidth:0} × {text.ActualHeight:0} instead of {needed.Width:0} × {needed.Height:0})");
        }
        var place = text.TransformToVisual(root).TransformBounds(new Rect(0, 0, text.ActualWidth, text.ActualHeight));
        var isOutside = place.Left < room.Left - Tolerance || place.Right > room.Right + Tolerance
            || place.Top < room.Top - Tolerance || place.Bottom > room.Bottom + Tolerance;
        return isOutside ? "partly out of sight" : null;
    }

    /// <summary>The size that a text would like to have, with as much width as it has if it can use several lines.</summary>
    private static Size Needed(TextBlock text)
    {
        var probe = new TextBlock
        {
            Text = text.Text, FontFamily = text.FontFamily, FontSize = text.FontSize, FontStyle = text.FontStyle,
            FontWeight = text.FontWeight, CharacterSpacing = text.CharacterSpacing, LineHeight = text.LineHeight,
            LineStackingStrategy = text.LineStackingStrategy,
            TextLineBounds = text.TextLineBounds, TextWrapping = text.TextWrapping, Padding = text.Padding, Language = text.Language,
            IsTextScaleFactorEnabled = text.IsTextScaleFactorEnabled, OpticalMarginAlignment = text.OpticalMarginAlignment,
        };
        // What is in a window is rounded to pixels, and this is not.
        var width = text.TextWrapping == TextWrapping.NoWrap ? double.PositiveInfinity : text.ActualWidth + 2;
        probe.Measure(new Size(width, double.PositiveInfinity));
        return probe.DesiredSize;
    }

    /// <summary>Everything that somebody can reach by scrolling.</summary>
    private static Rect Scrollable(FrameworkElement scroller, UIElement root, Rect room)
    {
        var view = scroller.TransformToVisual(root).TransformBounds(new Rect(0, 0, scroller.ActualWidth, scroller.ActualHeight));
        const double far = 1e6;
        var owner = Around<ScrollViewer>(scroller);
        var (left, right) = owner is { ScrollableWidth: > 0 }
            ? (-far, far)
            : (Math.Max(view.Left, room.Left), Math.Min(view.Right, room.Right));
        var (top, bottom) = owner is { ScrollableHeight: > 0 }
            ? (-far, far)
            : (Math.Max(view.Top, room.Top), Math.Min(view.Bottom, room.Bottom));
        return new Rect(left, top, Math.Max(right - left, 0), Math.Max(bottom - top, 0));
    }

    private static string NameOf(Control control)
    {
        var peer = FrameworkElementAutomationPeer.FromElement(control) ?? FrameworkElementAutomationPeer.CreatePeerForElement(control);
        var name = peer?.GetName() ?? "";
        // The button at the top of a group speaks for the group.
        return name.Length == 0 && control is ToggleButton && Around<Expander>(control) is { } group
            ? AutomationProperties.GetName(group)
            : name;
    }

    /// <summary>The closest element of a kind that something is in.</summary>
    private static T? Around<T>(DependencyObject element)
        where T : DependencyObject
    {
        var parent = VisualTreeHelper.GetParent(element);
        while (parent is not null and not T) parent = VisualTreeHelper.GetParent(parent);
        return parent as T;
    }

    /// <summary>The types around a control, which is all there is to find it by when it has no name.</summary>
    private static string Whereabouts(DependencyObject element)
    {
        List<string> types = [];
        var parent = VisualTreeHelper.GetParent(element);
        while (parent is not null && types.Count < 6)
        {
            var type = parent.GetType().Name;
            types.Add(parent is FrameworkElement { Name: { Length: > 0 } name } ? $"{type} {name}" : type);
            parent = VisualTreeHelper.GetParent(parent);
        }
        return string.Join(" < ", types);
    }

    private static string Shortened(string text)
    {
        var line = text.ReplaceLineEndings(" ");
        return line.Length > 60 ? $"{line[..60]}…" : line;
    }
}
