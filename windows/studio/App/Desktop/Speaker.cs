using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Media;

namespace Screenshot.Studio.Desktop;

/// <summary>Tells people who use a screen reader what has changed without them having done it.</summary>
internal static class Speaker
{
    /// <param name="element">Where it has changed.</param>
    public static void Say(UIElement element, string text)
    {
        // What was said before is not interesting any more.
        PeerIn(element)?.RaiseNotificationEvent(
            AutomationNotificationKind.ActionCompleted, AutomationNotificationProcessing.MostRecent, text, "screenshot.studio");
    }

    /// <summary>Not everything speaks for itself, but in a panel or a card there is always something that does.</summary>
    private static AutomationPeer? PeerIn(UIElement element)
    {
        if (FrameworkElementAutomationPeer.FromElement(element) is { } peer) return peer;
        if (FrameworkElementAutomationPeer.CreatePeerForElement(element) is { } made) return made;
        for (var index = 0; index < VisualTreeHelper.GetChildrenCount(element); index++)
        {
            if (VisualTreeHelper.GetChild(element, index) is UIElement child && PeerIn(child) is { } found) return found;
        }
        return null;
    }
}
