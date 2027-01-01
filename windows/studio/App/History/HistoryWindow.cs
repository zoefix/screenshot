using System.Globalization;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>
/// The captures that are kept on this computer: to find one again, to look at it closely, and to do something with it. What can be done is in
/// the other parts.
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
    private readonly Grid _library = new();
    private readonly HistoryHeader _header;
    private readonly InfoBar _notice = new() { Severity = InfoBarSeverity.Error };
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
        _root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _root.RowDefinitions.Add(new RowDefinition());
        foreach (var part in new FrameworkElement[] { _bar, _library, _viewer, _status, _target })
        {
            _root.Children.Add(part);
            if (part != _bar) Grid.SetRow(part, 1);
        }

        _library.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _library.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _library.RowDefinitions.Add(new RowDefinition());
        FrameworkElement[] parts = [_header, _notice, _grid, _nothing];
        for (var index = 0; index < parts.Length; index++)
        {
            _library.Children.Add(parts[index]);
            Grid.SetRow(parts[index], Math.Min(index, 2));
        }
        Motion.LetAppear(_viewer);
        _root.SizeChanged += (_, args) => Fit(args.NewSize.Width);
    }

    private void Fit(double width)
    {
        var edge = width < Roomy ? 16 : 28;
        _field.Control.Width = Math.Clamp(width * 0.4, 200, 420);
        _header.Margin = new Thickness(edge + 6, 4, edge + 6, 10);
        _notice.Margin = new Thickness(edge, 0, edge, 12);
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
        _bar.BackRequested += (_, _) => EndViewing();
        ConnectDragging();
        var find = new KeyboardAccelerator { Modifiers = VirtualKeyModifiers.Control, Key = VirtualKey.F };
        find.Invoked += (_, args) =>
        {
            args.Handled = true;
            EndViewing();
            _field.Control.Focus(FocusState.Keyboard);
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

    // Keeping up

    private async void Follow(HistoryChange change)
    {
        using var busy = PictureLoader.Expect();
        var isFirst = _model.Days is null;
        try
        {
            await _model.Take(change);
            // The arrow keys work as soon as the window is there.
            if (isFirst && _viewer.Entry is null) TakeKeyboard();
        }
        // The window goes on showing what it has shown.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }

    internal async void Seek(HistoryFilter filter)
    {
        using var busy = PictureLoader.Expect();
        _isAsked = true;
        await _model.Look(filter);
    }

    /// <summary>To the captures, or to what can be done when there are none.</summary>
    private void TakeKeyboard()
    {
        if (!_grid.TakeKeyboard(FocusState.Programmatic)) (_nothing.First ?? (Control)_field.Control).Focus(FocusState.Programmatic);
    }

    private void OnModelChanged()
    {
        _header.Show();
        _field.Show(_model.Filter.Query);
        ShowPlaceholder();
        _grid.Show(_dates);
        if (_isAsked) Speaker.Say(_header, _model.Shown.Count == 0 ? T("history.none") : _header.Summary());
        _isAsked = false;
        if (_viewer.Entry is { } viewed && !_isDeleting)
        {
            if (_model.Find(viewed.Id) is { } entry) ShowLarge(entry);
            else EndViewing();
        }
    }

    private void OnPreferenceChanged(string name)
    {
        if (name == Key.KeepsHistory.Name || name == Key.HistoryReadsText.Name) ShowPlaceholder();
        // Finished images look different from now on.
        var isLook = name.StartsWith(Key.Style.Name, StringComparison.Ordinal) || name == Key.Scale.Name;
        if (!isLook) return;
        _finished.Clear();
        _viewer.Renew(_dates);
    }

    private HistoryDates MakeDates() => new(
        Texts.Language, HistoryDates.Shows24Hours(CultureInfo.CurrentCulture), _time.GetUtcNow(), _time.LocalTimeZone, T);

    /// <summary>Another day, or another language.</summary>
    private async void Renew()
    {
        using var busy = PictureLoader.Expect();
        _dates = MakeDates();
        _midnight.Interval = HistoryDates.UntilTomorrow(_time.GetUtcNow(), _time.LocalTimeZone) + TimeSpan.FromSeconds(1);
        _midnight.Start();
        await _model.Use(new HistorySearch(_dates, T));
    }

    /// <summary>It may be a control in another window that has changed the language, so it has to finish first.</summary>
    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(() =>
    {
        Renew();
        Speak();
        _viewer.Renew(_dates);
    });

    private void Speak()
    {
        _field.Speak();
        _header.Speak();
        _viewer.Speak();
        _grid.Introduce(T("studio.pane.history"));
        _target.Child = Target();
        ShowTitle();
        if (_model.Days is not null) ShowPlaceholder();
    }

    private void ShowTitle()
    {
        Title = _viewer.Entry is { } entry ? entry.Name(T) : T("studio.pane.history");
        _bar.Subtitle = T("studio.pane.history");
    }

    // When there is nothing to see

    private void ShowPlaceholder()
    {
        if (_model.Days is not { } days) return;
        _grid.Visibility = days.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        if (days.Count > 0)
        {
            _nothing.Hide();
        }
        else if (_model.Count > 0)
        {
            var readsText = _desk.Preferences.Get(Key.HistoryReadsText);
            var all = TextButton(T("history.none.all"), () => Seek(HistoryFilter.None));
            var note = readsText ? "history.none.note" : "history.none.note.text";
            if (readsText) _nothing.Show("\uE721", "history.none", note, all);
            else _nothing.Show("\uE721", "history.none", note, all, TextButton(T("menu.settings"), () => _desk.AskFor(WindowKind.Settings)));
        }
        else if (_desk.Preferences.Get(Key.KeepsHistory))
        {
            _nothing.Show("\uE8B9", "history.empty", "history.empty.note");
        }
        else
        {
            var turnOn = TextButton(T("history.off.turnOn"), () => _desk.Preferences.Set(Key.KeepsHistory, true), "AccentButtonStyle");
            _nothing.Show("\uE81C", "history.off", "history.off.note", turnOn);
        }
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
