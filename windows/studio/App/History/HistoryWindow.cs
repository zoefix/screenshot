using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Screenshot.Studio.History;

/// <summary>
/// The captures that are kept on this computer: to find one again, to look at it closely, and to do something with it. This part says what
/// is where. How the window keeps up with what happens, and what can be done in it, is in the others.
/// </summary>
internal sealed partial class HistoryWindow : Window, IStudioWindow
{
    /// <summary>In points: with less room than this everything comes closer to the edges.</summary>
    private const double Roomy = 760;

    private readonly Desk _desk;
    private readonly TimeProvider _time;
    private readonly HistoryModel _model;
    private readonly FinishedFiles _finished;
    private readonly TitleBar _bar = Bar();
    private readonly HistorySearchField _field = new();
    private readonly Grid _root = new();
    private readonly InfoBar _notice = new() { Severity = InfoBarSeverity.Error };

    /// <summary>Without a color of its own, nothing could be dropped between the captures.</summary>
    private readonly Grid _library = new() { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
    private readonly HistoryHeader _header;
    private readonly CaptureGrid _grid;
    private readonly HistoryPlaceholder _nothing = new();
    private readonly CaptureViewer _viewer;
    private readonly HistoryStatus _status = new();
    private readonly Border _target = new()
    {
        Style = Look("DropTargetStyle"), Margin = new Thickness(8), Visibility = Visibility.Collapsed,
    };

    private readonly DispatcherQueueTimer _midnight;
    private readonly HistoryWatcher _watcher;
    private HistoryDates _dates;

    /// <summary>Somebody has just looked for something, and hears what came of it.</summary>
    private bool _isAsked;

    /// <param name="time">What the window takes for now.</param>
    public HistoryWindow(Desk desk, TimeProvider time)
    {
        (_desk, _time) = (desk, time);
        _dates = MakeDates();
        _model = new HistoryModel(desk.Captures, new HistorySearch(_dates, T));
        _finished = new FinishedFiles(desk.Jobs, FileCleaner.Delete);
        _header = new HistoryHeader(_model);
        _grid = new CaptureGrid(_model, new CaptureThumbnails(desk.Captures));
        _viewer = new CaptureViewer(desk, _finished, hasTools: true) { Visibility = Visibility.Collapsed };
        Fill();
        Content = _root;
        Frame = new WindowFrame(this, _root, _bar, new SizeInt32(1080, 760), new SizeInt32(640, 460), desk.Recorder);

        _midnight = DispatcherQueue.CreateTimer();
        _midnight.IsRepeating = false;
        _midnight.Tick += (_, _) => Renew();
        Connect();
        Renew();
        Speak();
        _watcher = new HistoryWatcher(desk.About.History, Follow);
        Follow(HistoryChange.Everything);
    }

    public WindowFrame Frame { get; }

    internal HistoryModel Model => _model;

    internal CaptureViewer Viewer => _viewer;

    internal HistoryStatus Status => _status;

    /// <summary>Everything as it was when the window opened.</summary>
    internal void Reset()
    {
        EndViewing();
        _status.Hide();
        _notice.IsOpen = false;
        _target.Visibility = Visibility.Collapsed;
        _model.Selection.None();
        Seek(HistoryFilter.None);
        _grid.Reveal(0);
    }

    // What is where

    private void Fill()
    {
        _bar.Content = _field.Control;
        Lay(_root, [_bar, _notice, _library, _viewer, _status, _target], rows: 3);
        Lay(_library, [_header, _grid, _nothing], rows: 2);
        Motion.LetAppear(_viewer);
        _notice.Closed += (_, _) => Fit(_root.ActualWidth);
        _root.SizeChanged += (_, args) => Fit(args.NewSize.Width);
    }

    /// <summary>Puts parts below each other. The last ones share the last row, which takes all the room that is left.</summary>
    private static void Lay(Grid grid, ReadOnlySpan<FrameworkElement> parts, int rows)
    {
        for (var row = 0; row < rows; row++)
        {
            grid.RowDefinitions.Add(new RowDefinition { Height = row < rows - 1 ? GridLength.Auto : new GridLength(1, GridUnitType.Star) });
        }
        for (var index = 0; index < parts.Length; index++)
        {
            grid.Children.Add(parts[index]);
            Grid.SetRow(parts[index], Math.Min(index, rows - 1));
        }
    }

    private void Fit(double width)
    {
        var edge = width < Roomy ? 16 : 28;
        _field.Control.Width = Math.Clamp(width * 0.4, 200, 420);
        _header.Margin = new Thickness(edge + 6, 4, edge + 6, 10);
        // It would keep its margins when it is closed.
        _notice.Margin = _notice.IsOpen ? new Thickness(edge, 4, edge, 8) : default;
        if (_viewer.Header is { } header) header.Margin = new Thickness(edge + 6, 4, edge + 6, 10);
        _grid.Fit(edge);
    }

    private void Connect()
    {
        _model.Changed += OnModelChanged;
        _model.Selection.Changed += _header.Show;
        _field.Changed += query => Seek(_model.Filter with { Query = query });
        _field.Left += () => _grid.TakeKeyboard(FocusState.Keyboard);
        _header.AppChosen += app => Seek(_model.Filter with { App = app });
        _header.Wanted += Perform;
        _grid.Wanted += Perform;
        _grid.MenuWanted += OpenMenu;
        _viewer.Wanted += Perform;
        _viewer.MenuWanted += OpenMenu;
        _viewer.Left += EndViewing;
        _viewer.Stepped += Step;
        _viewer.Told += TellOfText;
        _bar.BackRequested += (_, _) => EndViewing();
        ConnectDragging();
        var find = new KeyboardAccelerator { Modifiers = VirtualKeyModifiers.Control, Key = VirtualKey.F };
        find.Invoked += (_, args) =>
        {
            args.Handled = true;
            EndViewing();
            _field.Control.Focus(FocusState.Keyboard);
        };
        // The computer may have slept through midnight.
        Activated += (_, _) =>
        {
            if (_dates.DayOf(_time.GetUtcNow()) != _dates.Today) Renew();
        };
        _root.KeyboardAccelerators.Add(find);
        _root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;

        Texts.Changed += OnLanguageChanged;
        _desk.ImportFailed += OnImportFailed;
        _desk.Preferences.Changed += OnPreferenceChanged;
        Closed += (_, _) =>
        {
            Texts.Changed -= OnLanguageChanged;
            _desk.ImportFailed -= OnImportFailed;
            _desk.Preferences.Changed -= OnPreferenceChanged;
            _watcher.Dispose();
            _midnight.Stop();
            _viewer.Close();
            _finished.Clear();
        };
    }

    // One of them, large

    internal void View(CaptureEntry entry)
    {
        _library.Visibility = Visibility.Collapsed;
        _viewer.Visibility = Visibility.Visible;
        _bar.IsBackButtonVisible = true;
        _field.Control.Visibility = Visibility.Collapsed;
        _root.UpdateLayout();
        ShowLarge(entry);
        ShowTitle();
        _viewer.TakeKeyboard();
    }

    internal void EndViewing()
    {
        if (_viewer.Entry is null) return;
        _viewer.Close();
        _viewer.Visibility = Visibility.Collapsed;
        _library.Visibility = Visibility.Visible;
        _bar.IsBackButtonVisible = false;
        _field.Control.Visibility = Visibility.Visible;
        ShowTitle();
        _root.UpdateLayout();
        // The one that was looked at last may be out of sight by now.
        if (_model.Selection.Current is { } place) _grid.Reveal(place);
        TakeKeyboard();
    }

    private void ShowLarge(CaptureEntry entry) => _viewer.Show(
        entry, _model.VersionOf(entry.Id), _dates, _model.Next(entry.Id, -1) is not null, _model.Next(entry.Id, 1) is not null);

    private void Step(int distance)
    {
        if (_viewer.Entry is not { } entry || _model.Next(entry.Id, distance) is not { } next) return;
        // Among several that are selected, all of them stay so.
        if (!_model.HasSeveral(entry.Id)) _model.Selection.Only(next.Id);
        ShowLarge(next);
        ShowTitle();
    }
}
