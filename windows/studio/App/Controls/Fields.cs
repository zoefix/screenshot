using Microsoft.UI.Xaml.Controls;
using Windows.System;

namespace Screenshot.Studio.Controls;

/// <summary>What fields of a single line have in common.</summary>
internal static class Fields
{
    /// <summary>Somebody is done with a field when they press Enter, unless that only ends a word of an input method.</summary>
    public static void OnEnter(TextBox field, Action finish)
    {
        var isComposing = false;
        field.TextCompositionStarted += (_, _) => isComposing = true;
        field.TextCompositionEnded += (_, _) => isComposing = false;
        field.KeyDown += (_, args) =>
        {
            if (args.Key != VirtualKey.Enter || isComposing) return;
            args.Handled = true;
            finish();
        };
    }
}
