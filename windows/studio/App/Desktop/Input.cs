using Microsoft.UI.Input;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Keyboard;
using Windows.System;
using Windows.UI.Core;

namespace Screenshot.Studio.Desktop;

/// <summary>What the keyboard in use says and types.</summary>
internal static class Input
{
    private const uint KeyToLetter = 2;

    /// <summary>What a key types without any other, or nothing.</summary>
    public static char? Letter(ushort key)
    {
        // The highest bit marks accents that wait for the next letter.
        var letter = (char)(Win32.MapVirtualKeyEx(key, KeyToLetter, Win32.GetKeyboardLayout(0)) & 0xFFFF);
        return letter > ' ' ? letter : null;
    }

    /// <summary>The names of the keys, on this keyboard.</summary>
    public static IReadOnlyList<string> Names(HotKey key) => KeyNames.Of(key, Letter);

    public static Modifiers Held()
    {
        var held = Modifiers.None;
        if (IsDown(VirtualKey.Control)) held |= Modifiers.Control;
        if (IsDown(VirtualKey.Menu)) held |= Modifiers.Alt;
        if (IsDown(VirtualKey.Shift)) held |= Modifiers.Shift;
        if (IsDown(VirtualKey.LeftWindows) || IsDown(VirtualKey.RightWindows)) held |= Modifiers.Windows;
        return held;
    }

    public static bool IsModifier(VirtualKey key) => key
        is VirtualKey.Control or VirtualKey.LeftControl or VirtualKey.RightControl
        or VirtualKey.Menu or VirtualKey.LeftMenu or VirtualKey.RightMenu
        or VirtualKey.Shift or VirtualKey.LeftShift or VirtualKey.RightShift
        or VirtualKey.LeftWindows or VirtualKey.RightWindows;

    /// <summary>The key of an event, together with what is held down.</summary>
    public static HotKey Pressed(KeyRoutedEventArgs args) => new(Held(), (ushort)args.Key);

    private static bool IsDown(VirtualKey key) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(CoreVirtualKeyStates.Down);
}
