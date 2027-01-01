using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using WinRT.Interop;

namespace Screenshot.Studio.Shell;

/// <summary>What all windows have in common: their place on the screen, their title bar and what is behind everything.</summary>
internal sealed class WindowFrame
{
    private readonly Window _window;
    private readonly Grid _root;

    /// <param name="root">Everything in the window.</param>
    /// <param name="size">To begin with, in points.</param>
    /// <param name="least">As small as the user can make it.</param>
    public WindowFrame(Window window, Grid root, TitleBar bar, SizeInt32 size, SizeInt32 least, KeyRecorder recorder)
    {
        (_window, _root, Size, Least) = (window, root, size, least);
        Handle = WindowNative.GetWindowHandle(window);
        window.ExtendsContentIntoTitleBar = true;
        window.SetTitleBar(bar);
        window.AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        window.AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "Screenshot.ico"));
        if (MicaController.IsSupported()) window.SystemBackdrop = new MicaBackdrop();
        else root.Style = Parts.Look("PlainWindowStyle");
        root.ActualThemeChanged += (_, _) => FollowTheme();
        Resize(size);
        // Another screen may have more or fewer pixels in each point.
        root.Loaded += (_, _) => root.XamlRoot.Changed += (_, _) => Limit();

        KeyListener.Listen(window, root, recorder);
        Shield.Add(Handle);
        Texts.Changed += Speak;
        window.Closed += (_, _) =>
        {
            Texts.Changed -= Speak;
            Dialogs.Forget(root.XamlRoot);
            Shield.Remove(Handle);
            Closed?.Invoke();
        };
        Speak();
        FollowTheme();
    }

    public event Action? Closed;

    public nint Handle { get; }

    public SizeInt32 Size { get; }

    public SizeInt32 Least { get; }

    public Window Window => _window;

    public FrameworkElement Root => _root;

    /// <summary>In front of all others, with the keyboard. The other program has allowed that.</summary>
    public void ComeToFront()
    {
        if (_window.AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } presenter) presenter.Restore();
        _window.Activate();
        Win32.SetForegroundWindow(Handle);
    }

    /// <summary>In the middle of the screen, and never larger than it.</summary>
    /// <param name="size">In points.</param>
    public void Resize(SizeInt32 size)
    {
        var area = Area;
        var (width, height) = Pixels(size, area);
        Limit();
        _window.AppWindow.MoveAndResize(
            new RectInt32(area.X + (area.Width - width) / 2, area.Y + (area.Height - height) / 2, width, height));
    }

    /// <summary>What the screen with the window has room for.</summary>
    private RectInt32 Area => DisplayArea.GetFromWindowId(_window.AppWindow.Id, DisplayAreaFallback.Nearest).WorkArea;

    private (int Width, int Height) Pixels(SizeInt32 points, RectInt32 area)
    {
        var scale = Win32.GetDpiForWindow(Handle) / 96.0;
        return (Math.Min((int)Math.Round(points.Width * scale), area.Width), Math.Min((int)Math.Round(points.Height * scale), area.Height));
    }

    /// <summary>The system counts the smallest size in pixels.</summary>
    private void Limit()
    {
        if (_window.AppWindow?.Presenter is not OverlappedPresenter presenter) return;
        var (width, height) = Pixels(Least, Area);
        if (presenter.PreferredMinimumWidth != width) presenter.PreferredMinimumWidth = width;
        if (presenter.PreferredMinimumHeight != height) presenter.PreferredMinimumHeight = height;
    }

    /// <summary>Chinese and Japanese share characters that look different in each of them.</summary>
    private void Speak() => _root.Language = Languages.Culture(Texts.Language).Name;

    /// <summary>The buttons in the corner are drawn by the system, and they do not notice by themselves.</summary>
    private void FollowTheme() =>
        _window.AppWindow.TitleBar.PreferredTheme = _root.ActualTheme == ElementTheme.Dark ? TitleBarTheme.Dark : TitleBarTheme.Light;
}
