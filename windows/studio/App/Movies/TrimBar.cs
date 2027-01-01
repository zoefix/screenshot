using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Editor;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>The whole movie at a glance, with two handles for the part to keep and the playhead between them.</summary>
internal sealed partial class TrimBar : Compound
{
    /// <summary>In points.</summary>
    public const double Tall = 52;

    /// <summary>How wide each handle is. The pictures begin and end between them.</summary>
    private const double Grip = 13;

    /// <summary>How far the playhead reaches beyond the bar.</summary>
    private const double Over = 4;
    private const double Head = 5;

    private readonly Grid _strip = new() { CornerRadius = new CornerRadius(5) };
    private readonly Canvas _canvas = new() { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
    private readonly Border _before = new() { Style = Look("TrimShadeStyle"), Height = Tall };
    private readonly Border _after = new() { Style = Look("TrimShadeStyle"), Height = Tall };
    private readonly Border _frame = new() { Height = Tall };
    private readonly (Border Face, TrimMark Mark) _start = Handle(new CornerRadius(7, 0, 0, 7));
    private readonly (Border Face, TrimMark Mark) _end = Handle(new CornerRadius(0, 7, 7, 0));
    private readonly TrimMark _head = new(new Border { Style = Look("PlayheadStyle"), Height = Tall + 2 * Over }) { Width = Head + 12 };

    private MovieModel? _model;
    private MovieStrip _shown = MovieStrip.None;
    private bool _isSeeking;

    public TrimBar()
    {
        Height = Tall;
        // Screen readers hear about the three places, and not about the pictures.
        AutomationProperties.SetAccessibilityView(_strip, AccessibilityView.Raw);
        _strip.Margin = new Thickness(Grip, 0, Grip, 0);
        foreach (var part in new UIElement[] { _before, _after, _frame, _start.Mark, _head, _end.Mark }) _canvas.Children.Add(part);
        Canvas.SetTop(_head, -Over);
        // The handles come before the playhead where they are in the same place, or nobody could get hold of them.
        Canvas.SetZIndex(_start.Mark, 1);
        Canvas.SetZIndex(_end.Mark, 1);
        Content = new Grid { Children = { _strip, _canvas } };
        Fill(MovieStrip.None);

        _canvas.SizeChanged += (_, _) => Arrange();
        _canvas.PointerPressed += OnPressed;
        _canvas.PointerMoved += (_, args) =>
        {
            if (_isSeeking) Seek(args);
        };
        _canvas.PointerReleased += (_, args) => _canvas.ReleasePointerCapture(args.Pointer);
        _canvas.PointerCaptureLost += (_, _) => _isSeeking = false;

        // Somebody has taken hold of the middle of a handle, and not of the edge that counts.
        _start.Mark.Pulled += x => Change(model => model.SetStart(SecondAt(x + Grip / 2)));
        _end.Mark.Pulled += x => Change(model => model.SetEnd(SecondAt(x - Grip / 2)));
        _head.Pulled += x => Change(model => model.GoWithin(SecondAt(x)));
        _start.Mark.Wanted += second => Change(model => model.SetStart(second));
        _end.Mark.Wanted += second => Change(model => model.SetEnd(second));
        _head.Wanted += second => Change(model => model.GoWithin(second));
    }

    /// <summary>Somebody does something with the bar, so the movie must not go on by itself.</summary>
    public event Action? Touched;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        Tips.Set(_start.Mark, T("movie.start"), MovieKeys.Caption(MovieAction.SetStart));
        Tips.Set(_end.Mark, T("movie.end"), MovieKeys.Caption(MovieAction.SetEnd));
        AutomationProperties.SetName(_head, T("access.movie.position"));
    }

    public void Open(MovieModel model) => _model = model;

    // Nobody has walked there, so there is no frame around it.
    public void TakeKeyboard() => _head.Focus(FocusState.Pointer);

    /// <summary>Shows everything but the playhead as it is now.</summary>
    public void Show()
    {
        if (_model is not { } model) return;
        if (model.Strip != _shown) Fill(model.Strip);
        _frame.Style = Look(model.IsWhole ? "QuietTrimFrameStyle" : "TrimFrameStyle");
        _start.Face.Style = _end.Face.Style = Look(model.IsWhole ? "QuietTrimHandleStyle" : "TrimHandleStyle");
        Arrange();
    }

    /// <summary>The playhead is somewhere else.</summary>
    public void ShowTime()
    {
        if (_model is not { } model) return;
        _head.Show(model.Time, model.Start, model.End, model.Step);
        _head.Put(PlaceOf(model.Time) - Head / 2);
    }

    private static (Border Face, TrimMark Mark) Handle(CornerRadius corners)
    {
        var notch = new Border { Style = Look("TrimNotchStyle") };
        var face = new Border { Width = Grip, Height = Tall, CornerRadius = corners, Child = notch };
        return (face, new TrimMark(face));
    }

    private double Room => Math.Max(_canvas.ActualWidth - 2 * Grip, 0);

    private double PlaceOf(double second) => Grip + (_model is { Seconds: > 0 } model ? Room * second / model.Seconds : 0);

    private double SecondAt(double x) => _model is { } model && Room > 0 ? (x - Grip) / Room * model.Seconds : 0;

    private void Arrange()
    {
        if (_model is not { } model || Room <= 0) return;
        var (start, end) = (PlaceOf(model.Start), PlaceOf(model.End));
        Canvas.SetLeft(_before, Grip);
        _before.Width = Math.Max(start - Grip, 0);
        Canvas.SetLeft(_after, end);
        _after.Width = Math.Max(Grip + Room - end, 0);
        Canvas.SetLeft(_frame, start);
        _frame.Width = Math.Max(end - start, 0);
        _start.Mark.Put(start - Grip);
        _end.Mark.Put(end);
        var shortest = Math.Min(MovieModel.Shortest, model.Seconds);
        _start.Mark.Show(model.Start, 0, Math.Max(model.End - shortest, 0), model.Step);
        _end.Mark.Show(model.End, Math.Min(model.Start + shortest, model.Seconds), model.Seconds, model.Step);
        ShowTime();
    }

    /// <summary>Puts the pictures next to each other, each in the middle of its part of the bar.</summary>
    private void Fill(MovieStrip strip)
    {
        _shown = strip;
        _strip.Children.Clear();
        _strip.ColumnDefinitions.Clear();
        for (var index = 0; index < Math.Max(strip.Count, 1); index++)
        {
            var cell = new Border { Style = Look("TrimCellStyle") };
            if (strip.Count > 0)
            {
                var picture = Bitmaps.Of(strip.Picture(index).ToArray(), strip.Width, strip.Height);
                cell.Background = new ImageBrush { ImageSource = picture, Stretch = Stretch.UniformToFill };
            }
            Grid.SetColumn(cell, index);
            _strip.ColumnDefinitions.Add(new ColumnDefinition());
            _strip.Children.Add(cell);
        }
    }

    private void Change(Action<MovieModel> change)
    {
        if (_model is not { } model) return;
        Touched?.Invoke();
        change(model);
    }

    // The pointer, wherever there is no handle

    private void OnPressed(object sender, PointerRoutedEventArgs args)
    {
        if (!args.GetCurrentPoint(_canvas).Properties.IsLeftButtonPressed) return;
        args.Handled = true;
        _head.Focus(FocusState.Pointer);
        _isSeeking = _canvas.CapturePointer(args.Pointer);
        Seek(args);
    }

    private void Seek(PointerRoutedEventArgs args)
    {
        var x = args.GetCurrentPoint(_canvas).Position.X;
        Change(model => model.GoWithin(SecondAt(x)));
    }
}
