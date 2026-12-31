using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.System;

namespace Screenshot.Studio.Controls;

/// <summary>Passes everything that is typed in a window on to the recorder, before any control gets it.</summary>
internal static class KeyListener
{
    /// <param name="root">Everything in the window.</param>
    public static void Listen(Window window, UIElement root, KeyRecorder recorder)
    {
        root.PreviewKeyDown += (_, args) => OnDown(recorder, args);
        root.PreviewKeyUp += (_, args) => OnUp(recorder, args);
        window.Activated += (_, args) =>
        {
            if (args.WindowActivationState == WindowActivationState.Deactivated) recorder.Stop();
        };
    }

    private static void OnDown(KeyRecorder recorder, KeyRoutedEventArgs args)
    {
        if (recorder.Slot is null) return;
        if (Input.IsModifier(args.Key))
        {
            recorder.Hold(Input.Held());
            args.Handled = true;
        }
        // The keyboard repeats what is held down, such as the key that has started all this.
        else if (args.KeyStatus.WasKeyDown || recorder.Press(Input.Pressed(args)))
        {
            args.Handled = true;
        }
    }

    private static void OnUp(KeyRecorder recorder, KeyRoutedEventArgs args)
    {
        if (recorder.Slot is null) return;
        // Windows tells only when this one is let go.
        if (args.Key == VirtualKey.Snapshot) args.Handled = recorder.Press(Input.Pressed(args));
        recorder.Hold(Input.Held());
        // Alt by itself would open a menu.
        if (Input.IsModifier(args.Key)) args.Handled = true;
    }
}
