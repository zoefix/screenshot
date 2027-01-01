using System.Diagnostics;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using WinRT;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>How the image lies on the canvas, in lengths of the window.</summary>
/// <param name="Content">The captured part of it, without what the look adds.</param>
/// <param name="Zoom">Compared with its size on the screen.</param>
/// <param name="Offset">How far it has been scrolled, which <paramref name="Content"/> takes into account.</param>
internal readonly record struct EditorPlace(EditorSpot Content, double Zoom, (double X, double Y) Offset);

/// <summary>
/// The image with everything that is drawn on it. The engine paints it into a panel, at most once for each frame, and only when something
/// has changed. What the pointer does with it, and the field in which a text is typed, are in the other parts.
/// </summary>
internal sealed partial class EditorCanvas : Compound
{
    private readonly SwapChainPanel _panel = new();
    private readonly Border _layer = new();
    private readonly ScrollBar _across = Bar(Orientation.Horizontal);
    private readonly ScrollBar _down = Bar(Orientation.Vertical);
    private readonly Glide _glide = new();

    private EditorEngine? _engine;
    private EditorModel? _model;
    private bool _isAttached;

    /// <summary>What is on the screen is not how everything is now.</summary>
    private bool _isStale;
    private bool _isRunning;
    private long _last;

    public EditorCanvas()
    {
        var root = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        foreach (var part in new UIElement[] { _panel, _layer, _field, _across, _down }) root.Children.Add(part);
        Content = root;
        (IsTabStop, UseSystemFocusVisuals, FocusVisualMargin) = (true, true, new Thickness(2));
        _panel.SizeChanged += (_, _) => Fit();
        _panel.CompositionScaleChanged += (_, _) => Fit();
        _across.Scroll += (_, args) => Scroll((args.NewValue, _model?.State.Offset.Y ?? 0));
        _down.Scroll += (_, args) => Scroll((_model?.State.Offset.X ?? 0, args.NewValue));
        foreach (var bar in new[] { _across, _down })
        {
            // Nobody draws on them.
            bar.PointerEntered += (_, _) => Wear(InputSystemCursorShape.Arrow);
            bar.PointerMoved += (_, args) => args.Handled = !IsDrawing;
        }
        ListenToField();
        ListenToRest();
    }

    /// <summary>The image lies somewhere else now, or has another size.</summary>
    public event Action? Placed;

    /// <summary>The graphics card is gone. Only opening the capture again helps.</summary>
    public event Action? Lost;

    /// <summary>Null as long as there is no image.</summary>
    public EditorPlace? Place => _model?.State is { } state ? new EditorPlace(state.Content, state.Zoom, state.Offset) : null;

    /// <summary>Lies over the image and below the tools, as large as the canvas. What it does not take reaches the image.</summary>
    public UIElement? Layer
    {
        get => _layer.Child;
        set => _layer.Child = value;
    }

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        AutomationProperties.SetName(this, T("editor.canvas"));
        AutomationProperties.SetHelpText(this, T("access.draw.help"));
        AutomationProperties.SetName(_field, T("marks.tool.text"));
    }

    /// <summary>Shows a capture from now on.</summary>
    public void Open(EditorEngine engine, EditorModel model)
    {
        (_engine, _model, _isAttached) = (engine, model, false);
        model.Changed += Show;
        Fit();
    }

    /// <summary>Lets go of the capture, before the engine goes.</summary>
    public void Close()
    {
        Rest();
        _glide.Stop();
        _clock.Stop();
        if (_model is { } model) model.Changed -= Show;
        (_engine, _model, _gesture) = (null, null, Gesture.None);
        ShowField(null);
    }

    // Nobody has walked there, so there is no frame around it.
    public void TakeKeyboard() => Focus(FocusState.Pointer);

    /// <summary>Paints everything anew with the next frame.</summary>
    public void Invalidate()
    {
        _isStale = true;
        Run();
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new EditorCanvasPeer(this);

    private static ScrollBar Bar(Orientation orientation) => new()
    {
        Orientation = orientation, IndicatorMode = ScrollingIndicatorMode.MouseIndicator, IsTabStop = false,
        Visibility = Visibility.Collapsed,
        HorizontalAlignment = orientation == Orientation.Vertical ? HorizontalAlignment.Right : HorizontalAlignment.Stretch,
        VerticalAlignment = orientation == Orientation.Vertical ? VerticalAlignment.Stretch : VerticalAlignment.Bottom,
    };

    /// <summary>As many pixels as the screen has below it, whatever the size of the window.</summary>
    private void Fit()
    {
        if (_engine is not { } engine || _model is not { } model || _panel.ActualWidth < 1 || _panel.ActualHeight < 1) return;
        var scale = (double)_panel.CompositionScaleX;
        var (width, height) = ((int)Math.Round(_panel.ActualWidth * scale), (int)Math.Round(_panel.ActualHeight * scale));
        if (!(_isAttached ? engine.Resize(width, height, scale) : Attach(engine, width, height, scale)))
        {
            Lost?.Invoke();
            return;
        }
        _isAttached = true;
        model.Room = (_panel.ActualWidth, _panel.ActualHeight);
        // The same part of the image, as sharp as the screen.
        model.Settle();
    }

    private bool Attach(EditorEngine engine, int width, int height, double scale)
    {
        var isDone = engine.Attach(((IWinRTObject)_panel).NativeObject.ThisPtr, width, height, scale);
        GC.KeepAlive(_panel);
        return isDone;
    }

    /// <summary>Follows everything that the model says.</summary>
    private void Show()
    {
        if (_model is not { State: var state }) return;
        ShowBar(_across, state.Extent.Width, _panel.ActualWidth, state.Offset.X);
        ShowBar(_down, state.Extent.Height, _panel.ActualHeight, state.Offset.Y);
        ShowField(state.Typing);
        // Another tool needs another pointer, even if nobody moves it.
        _isPointerOld = true;
        Invalidate();
        Placed?.Invoke();
    }

    private static void ShowBar(ScrollBar bar, double extent, double room, double offset)
    {
        var most = Math.Max(extent - room, 0);
        bar.Visibility = most >= 1 ? Visibility.Visible : Visibility.Collapsed;
        (bar.Maximum, bar.ViewportSize, bar.LargeChange, bar.SmallChange) = (most, room, room * 0.9, Notch / 2);
        bar.Value = offset;
    }

    // One frame after the other

    private void Run()
    {
        if (_isRunning) return;
        (_isRunning, _last) = (true, Stopwatch.GetTimestamp());
        CompositionTarget.Rendering += OnRendering;
    }

    private void Rest()
    {
        if (!_isRunning) return;
        _isRunning = false;
        CompositionTarget.Rendering -= OnRendering;
    }

    private void OnRendering(object? sender, object args)
    {
        var elapsed = Stopwatch.GetElapsedTime(_last);
        _last = Stopwatch.GetTimestamp();
        // Several settings may have changed since the last time, and all of them count at once.
        _model?.Refresh();
        if (_glide.IsMoving) _model?.ScrollTo(_glide.Step(elapsed));
        var isStraying = Stray(elapsed);
        RenewPointer();
        if (_isStale && _isAttached && _engine is { } engine)
        {
            _isStale = false;
            if (!engine.Draw())
            {
                Rest();
                Lost?.Invoke();
                return;
            }
        }
        // While nothing changes, nothing is painted either.
        if (!_glide.IsMoving && !isStraying) Rest();
    }
}
