using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>Questions and news that the user has to deal with first.</summary>
internal static class Dialogs
{
    /// <summary>There can only be one at a time.</summary>
    private static ContentDialog? s_open;

    /// <summary>Asks before something happens. The Enter key says yes only where nothing is lost.</summary>
    /// <param name="owner">Whatever the question is about.</param>
    /// <param name="content">A text, or anything to fill in.</param>
    public static Task<bool> Ask(FrameworkElement owner, string title, object content, string yes, bool isHarmless) =>
        Show(owner, new ContentDialog
        {
            Title = title, Content = content, PrimaryButtonText = yes, CloseButtonText = T("action.cancel"),
            DefaultButton = isHarmless ? ContentDialogButton.Primary : ContentDialogButton.Close,
        });

    public static Task<bool> Tell(FrameworkElement owner, string title, string text) => Show(owner, new ContentDialog
    {
        Title = title, Content = Words(text), CloseButtonText = T("action.close"), DefaultButton = ContentDialogButton.Close,
    });

    /// <summary>As if the user had said no.</summary>
    public static void Dismiss() => s_open?.Hide();

    /// <summary>A window has closed, and what lay on it is gone without an answer.</summary>
    public static void Forget(XamlRoot? root)
    {
        if (s_open is not null && s_open.XamlRoot == root) s_open = null;
    }

    private static async Task<bool> Show(FrameworkElement owner, ContentDialog dialog)
    {
        if (s_open is not null || owner.XamlRoot is null) return false;
        dialog.XamlRoot = owner.XamlRoot;
        // It is no part of the page, so it would follow Windows instead.
        dialog.RequestedTheme = owner.ActualTheme;
        dialog.Style = Look("DefaultContentDialogStyle");
        s_open = dialog;
        try
        {
            return await dialog.ShowAsync() == ContentDialogResult.Primary;
        }
        finally
        {
            if (s_open == dialog) s_open = null;
        }
    }
}
