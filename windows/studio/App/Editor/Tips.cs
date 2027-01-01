using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Windows.UI;

namespace Screenshot.Studio.Editor;

/// <summary>What the buttons of the editor are called, and which keys do the same.</summary>
internal static class Tips
{
    public static void Set(FrameworkElement button, string name, EditorAction action) => Set(button, name, EditorKeys.Caption(action));

    /// <param name="keys">As people write them, or null where there are none.</param>
    public static void Set(FrameworkElement button, string name, string? keys)
    {
        AutomationProperties.SetName(button, name);
        AutomationProperties.SetAcceleratorKey(button, keys ?? "");
        ToolTipService.SetToolTip(button, keys is null ? name : $"{name} ({keys})");
    }
}

internal static class MarkColors
{
    /// <param name="color"><c>0xRRGGBB</c></param>
    public static Color Of(int color) => Color.FromArgb(255, (byte)(color >> 16), (byte)(color >> 8), (byte)color);

    public static int Of(Color color) => color.R << 16 | color.G << 8 | color.B;
}
