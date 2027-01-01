using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Hosting;
using Windows.UI.ViewManagement;

namespace Screenshot.Studio.Desktop;

/// <summary>Whether and how things move.</summary>
internal static class Motion
{
    private static readonly UISettings s_system = new();
    private static bool s_isStill;

    /// <summary>The user has turned animations off in Windows, or somebody takes pictures.</summary>
    public static bool IsCalm => s_isStill || !s_system.AnimationsEnabled;

    /// <summary>From now on nothing moves.</summary>
    public static void HoldStill() => s_isStill = true;

    /// <summary>From now on something fades in whenever it becomes visible.</summary>
    public static void LetAppear(UIElement element)
    {
        if (IsCalm) return;
        var fade = ElementCompositionPreview.GetElementVisual(element).Compositor.CreateScalarKeyFrameAnimation();
        (fade.Target, fade.Duration) = ("Opacity", TimeSpan.FromMilliseconds(220));
        fade.InsertKeyFrame(0, 0);
        fade.InsertKeyFrame(1, 1);
        ElementCompositionPreview.SetImplicitShowAnimation(element, fade);
    }

    /// <summary>Begins fast and ends slowly.</summary>
    /// <param name="share">Of the time, from 0 to 1.</param>
    public static double Ease(double share) => 1 - Math.Pow(1 - Math.Clamp(share, 0, 1), 3);
}
