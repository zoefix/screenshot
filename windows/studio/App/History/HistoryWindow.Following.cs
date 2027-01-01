using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>Keeps the window up to date with the captures, with what somebody looks for, with the settings and with the time.</summary>
internal sealed partial class HistoryWindow
{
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
            var all = TextButton(T("history.none.all"), ShowAll);
            var settings = TextButton(T("menu.settings"), () => _desk.AskFor(WindowKind.Settings, pane: Pane.Privacy));
            if (_desk.Preferences.Get(Key.HistoryReadsText)) _nothing.Show("\uE721", "history.none", "history.none.note", all);
            else _nothing.Show("\uE721", "history.none", "history.none.note.text", all, settings);
        }
        else if (_desk.Preferences.Get(Key.KeepsHistory))
        {
            _nothing.Show("\uE8B9", "history.empty", "history.empty.note");
        }
        else
        {
            _nothing.Show("\uE81C", "history.off", "history.off.note", TextButton(T("history.off.turnOn"), TurnOn, "AccentButtonStyle"));
        }
    }

    private async void ShowAll()
    {
        using var busy = PictureLoader.Expect();
        await _model.Look(HistoryFilter.None);
        // The button is not there any more.
        TakeKeyboard();
    }

    private void TurnOn()
    {
        _desk.Preferences.Set(Key.KeepsHistory, true);
        TakeKeyboard();
    }
}
