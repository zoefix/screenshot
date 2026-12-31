using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>Keys next to each other, as they look on a keyboard.</summary>
internal static class KeyCaps
{
    /// <param name="names">What is written on each of them.</param>
    public static StackPanel Of(IEnumerable<string> names, bool isLarge = false)
    {
        var row = Row(isLarge ? 8 : 4);
        foreach (var name in names)
        {
            var words = Words(name, isLarge ? "LargeKeyNameStyle" : "KeyNameStyle");
            AutomationProperties.SetAccessibilityView(words, AccessibilityView.Raw);
            row.Children.Add(new Border { Style = Look(isLarge ? "LargeKeyCapStyle" : "KeyCapStyle"), Child = words });
        }
        return row;
    }

    /// <summary>For screen readers and in the middle of a sentence.</summary>
    public static string Spoken(IEnumerable<string> names) => string.Join("+", names);
}
