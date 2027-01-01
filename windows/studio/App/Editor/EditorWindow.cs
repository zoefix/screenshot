using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>
/// One capture to draw on, with the tools right below it and its look at the side. This part says what is where. How a capture is opened,
/// and what the keys and the buttons do, is in the others.
/// </summary>
internal sealed partial class EditorWindow : Window, IStudioWindow
{
    /// <summary>In points: with less room than this the look lies over the image, and only on request.</summary>
    private const double Roomy = 980;

    private readonly Desk _desk;
    private readonly string _capture;
    private readonly TitleBar _bar = Bar();
    private readonly Grid _root = new();
    private readonly EditorHeader _header = new();
    private readonly InfoBar _unsaved = new() { Severity = InfoBarSeverity.Warning, IsClosable = false };
    private readonly InfoBar _notice = new() { Severity = InfoBarSeverity.Error };
    private readonly Grid _stage = new();
    private readonly EditorCanvas _canvas = new();
    private readonly OptionPalette _options = new();
    private readonly ToolPalette _tools = new();
    private readonly CropPalette _crop = new();
    private readonly StackPanel _palettes;
    private readonly ProgressRing _ring = new() { Width = 40, Height = 40, Visibility = Visibility.Collapsed };
    private readonly HistoryPlaceholder _nothing = new();
    private readonly HistoryStatus _status = new() { VerticalAlignment = VerticalAlignment.Top };
    private readonly Border _side = new() { Width = LookPane.Breadth, Padding = new Thickness(0, 12, 0, 0) };

    private CaptureEntry? _entry;

    /// <summary>When it was captured, as people write it.</summary>
    private string _date = "";
    private LookPane? _look;
    private bool _showsLook = true;

    /// <summary>The look lies over the image, which shows again as soon as somebody goes on with it.</summary>
    private bool _isAbove;
    private bool _isPeeking;

    /// <param name="capture">The identifier of the one that it is about.</param>
    public EditorWindow(Desk desk, string capture)
    {
        (_desk, _capture) = (desk, capture);
        _palettes = Column(8, _options, _tools, _crop);
        Fill();
        Content = _root;
        Frame = new WindowFrame(this, _root, _bar, new SizeInt32(1180, 800), new SizeInt32(760, 560), desk.Recorder);

        Connect();
        Speak();
        Open();
    }

    public WindowFrame Frame { get; }

    /// <summary>For whoever lays something over the image, such as the text that can be selected in it.</summary>
    internal EditorCanvas Canvas => _canvas;

    // What is where

    private void Fill()
    {
        FrameworkElement[] rows = [_bar, _header, _unsaved, _notice, _stage];
        foreach (var row in rows)
        {
            _root.RowDefinitions.Add(new RowDefinition { Height = row == _stage ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
            Grid.SetRow(row, _root.Children.Count);
            _root.Children.Add(row);
        }
        _stage.ColumnDefinitions.Add(new ColumnDefinition());
        _stage.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        (_palettes.HorizontalAlignment, _palettes.VerticalAlignment) = (HorizontalAlignment.Center, VerticalAlignment.Bottom);
        _palettes.Margin = new Thickness(16, 16, 16, 22);
        FrameworkElement[] parts = [new Border { Style = Look("DeskStyle") }, _canvas, _palettes, _ring, _nothing, _status, _side];
        foreach (var part in parts) _stage.Children.Add(part);
        foreach (var part in new UIElement[] { _options, _tools, _crop, _side }) Motion.LetAppear(part);
        _root.SizeChanged += (_, args) => Fit(args.NewSize.Width);
    }

    private void Fit(double width)
    {
        var edge = width < Roomy ? 16 : 28;
        _header.Margin = new Thickness(edge, 4, edge, 10);
        foreach (var line in new[] { _unsaved, _notice })
        {
            // It would keep its margins when it is closed.
            line.Margin = line.IsOpen ? new Thickness(edge, 0, edge, 8) : default;
        }
        var isAbove = width < Roomy;
        if (isAbove != _isAbove) (_isAbove, _isPeeking) = (isAbove, false);
        _side.Style = Look(isAbove ? "AboveStyle" : "BesideStyle");
        _side.HorizontalAlignment = isAbove ? HorizontalAlignment.Right : HorizontalAlignment.Stretch;
        Grid.SetColumn(_side, isAbove ? 0 : 1);
        _side.Visibility = _look is not null && (isAbove ? _isPeeking : _showsLook) ? Visibility.Visible : Visibility.Collapsed;
    }

    internal void ToggleLook()
    {
        if (_isAbove) _isPeeking = !_isPeeking;
        else _showsLook = !_showsLook;
        Fit(_root.ActualWidth);
        if (_side.Visibility == Visibility.Collapsed) _canvas.TakeKeyboard();
    }

    // What it says

    /// <summary>Says everything anew, in the language that it is now.</summary>
    private void Speak()
    {
        _bar.Subtitle = T("editor.title");
        _header.Speak();
        _canvas.Speak();
        _options.Speak();
        _tools.Speak();
        _crop.Speak();
        AutomationProperties.SetName(_ring, T("editor.title"));
        (_unsaved.Title, _unsaved.Message) = (T("editor.unsaved"), T("editor.unsaved.note"));
        _unsaved.ActionButton = TextButton(T("action.retry"), Retry);
        Introduce();
    }

    /// <summary>Says what is about this capture, as soon as somebody knows it.</summary>
    private void Introduce()
    {
        Title = _entry?.Name(T) ?? T("editor.title");
        _date = _entry is { } entry ? Dates().Moment(entry.Date) : "";
        if (_hasFailed) _nothing.Show("\uE7BA", "editor.failed", "editor.failed.note", TextButton(T("action.close"), Close));
        // A page of the settings speaks only one language, so there is a new one for another.
        _look?.Leave();
        _look = _model is { } model ? new LookPane(_desk, Frame, model) : null;
        _look?.Fit(_stage.ActualHeight);
        _side.Child = _look;
        Show();
    }

    /// <summary>Shows everything that the model knows.</summary>
    private void Show()
    {
        var state = _model?.State;
        _header.Show(state);
        _canvas.IsEnabled = state is not null;
        _palettes.Visibility = state is null ? Visibility.Collapsed : Visibility.Visible;
        if (_entry is { } entry)
        {
            var (width, height) = state is null ? (entry.Width, entry.Height) : (state.Width, state.Height);
            _header.Introduce(entry.Name(T), FormattableString.Invariant($"{width} × {height} · {_date}"));
        }
        var isUnsaved = state is { IsUnsaved: true };
        if (_unsaved.IsOpen != isUnsaved)
        {
            _unsaved.IsOpen = isUnsaved;
            Fit(_root.ActualWidth);
        }
        if (_model is not { } model || state is null) return;
        _tools.Visibility = state.Crop is null ? Visibility.Visible : Visibility.Collapsed;
        _tools.Show(state, model.IsPicking);
        _options.Show(state.Options);
        _crop.Show(state.Crop);
        if (_look is { } look)
        {
            // What somebody crops is shown without its look.
            look.IsEnabled = state.Crop is null;
            look.Show();
        }
    }

    private static HistoryDates Dates() => new(
        Texts.Language, HistoryDates.Shows24Hours(CultureInfo.CurrentCulture), DateTimeOffset.UtcNow, TimeZoneInfo.Local, T);
}
