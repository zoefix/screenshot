using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>
/// All models of a service, to look through or to search. A name that is not among them can be used as well. The keyboard stays in the
/// field all the time, and the arrow keys walk through the list from there.
/// </summary>
public sealed partial class ModelBrowser : UserControl
{
    /// <summary>How far a key for a whole page goes.</summary>
    private const int Several = 7;

    private readonly ModelSetup _setup;
    private List<ModelLine> _lines = [];
    private IReadOnlyList<ModelChoice> _models = [];

    /// <summary>Halfway through a word of an input method, its keys belong to that.</summary>
    private bool _isComposing;

    internal ModelBrowser(ModelSetup setup)
    {
        _setup = setup;
        InitializeComponent();
        AutomationProperties.SetName(Lines, T("translation.model"));
        Again.Content = T("translation.model.refresh");
    }

    /// <summary>Somebody has chosen one.</summary>
    internal event Action? Done;

    /// <summary>It is about to be seen.</summary>
    internal void Begin()
    {
        _setup.Changed += Follow;
        Field.Text = "";
        Fill();
        Follow();
    }

    /// <summary>By now the lines have their places, and so has the one that is chosen.</summary>
    internal void Settle()
    {
        Lines.UpdateLayout();
        if (Lines.SelectedItem is { } line) Lines.ScrollIntoView(line, ScrollIntoViewAlignment.Leading);
        Field.Focus(FocusState.Programmatic);
    }

    internal void End() => _setup.Changed -= Follow;

    /// <summary>What somebody sees who has typed this.</summary>
    internal void Search(string query)
    {
        Field.Text = query;
        Fill();
    }

    // What there is

    private void Follow()
    {
        var isBusy = _setup.Phase == ModelPhase.Busy;
        (Ring.IsActive, Ring.Visibility) = (isBusy, isBusy ? Visibility.Visible : Visibility.Collapsed);
        Again.IsEnabled = !isBusy;
        if (!ReferenceEquals(_models, _setup.Models)) Fill();
    }

    private void Fill()
    {
        _models = _setup.Models;
        var (query, chosen) = (Field.Text, _setup.Choice);
        List<ModelLine> lines = [.. ModelSearch.Find(query, _models).Select(model => ModelLine.Of(model, model.Id == chosen.Id))];
        if (ModelSearch.Other(query, _models) is { } name) lines.Add(ModelLine.Typed(name));
        _lines = lines;
        Lines.ItemsSource = lines;
        // Whoever looks for something means the first one that was found.
        Mark(string.IsNullOrWhiteSpace(query) ? lines.FindIndex(line => line.IsChosen) : 0);

        Count.Text = Texts.Of("translation.model.count", _models.Count);
        var prompt = T(_models.Count == 0 ? "translation.model.prompt" : "translation.model.search");
        Field.PlaceholderText = prompt;
        AutomationProperties.SetName(Field, prompt);
    }

    /// <summary>The one that the Enter key chooses.</summary>
    private void Mark(int index)
    {
        if (index < 0 || index >= _lines.Count) return;
        Lines.SelectedIndex = index;
        Lines.ScrollIntoView(_lines[index]);
    }

    private void Choose(ModelLine line)
    {
        // It closes first, because what comes of the choice changes the page below it.
        Done?.Invoke();
        if (_models.FirstOrDefault(one => one.Id == line.Id) is { } model) _setup.Choose(model);
        else _setup.Choose(line.Id);
    }

    // The field, the list and the button

    private void OnTextChanged(object sender, TextChangedEventArgs args) => Fill();

    private void OnCompositionStarted(TextBox sender, TextCompositionStartedEventArgs args) => _isComposing = true;

    private void OnCompositionEnded(TextBox sender, TextCompositionEndedEventArgs args) => _isComposing = false;

    private void OnKeyDown(object sender, KeyRoutedEventArgs args)
    {
        if (_isComposing) return;
        switch (args.Key)
        {
            case VirtualKey.Down: Walk(1); break;
            case VirtualKey.Up: Walk(-1); break;
            case VirtualKey.PageDown: Walk(Several); break;
            case VirtualKey.PageUp: Walk(-Several); break;
            case VirtualKey.Enter when Lines.SelectedItem is ModelLine line: Choose(line); break;
            default: return;
        }
        args.Handled = true;
    }

    private void Walk(int distance)
    {
        if (_lines.Count == 0) return;
        Mark(Math.Clamp(Lines.SelectedIndex + distance, 0, _lines.Count - 1));
        // The keyboard has not moved, so nobody would say which one it is now.
        if (Lines.SelectedItem is ModelLine line) Speaker.Say(Field, line.ToString());
    }

    private void OnLineClicked(object sender, ItemClickEventArgs args)
    {
        if (args.ClickedItem is ModelLine line) Choose(line);
    }

    private void OnAgainClicked(object sender, RoutedEventArgs args) => _setup.Refresh();
}
