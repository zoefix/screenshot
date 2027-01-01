using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media.Animation;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Pages;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings;

/// <summary>The settings: a sidebar with the pages and a field to look for something, and next to it the page.</summary>
public sealed partial class SettingsWindow : Window, IStudioWindow
{
    /// <summary>In points: with less room than this everything comes closer to the edges.</summary>
    private const double Roomy = 640;

    /// <summary>In the order of the sidebar.</summary>
    private static readonly (Pane Pane, string Glyph)[] s_panes =
    [
        (Pane.General, "\uE713"), (Pane.Shortcuts, "\uE765"), (Pane.Capture, "\uF407"), (Pane.Style, "\uE771"),
        (Pane.Recording, "\uE714"), (Pane.Translation, "\uE8C1"), (Pane.Privacy, "\uEA18"), (Pane.About, "\uE946"),
    ];

    private readonly Desk _desk;
    private readonly WindowFrame _frame;
    private readonly List<NavigationViewItem> _items = [];
    private Pane _pane;
    private SettingsPage? _page;

    internal SettingsWindow(Desk desk, Pane pane)
    {
        _desk = desk;
        InitializeComponent();
        _frame = new WindowFrame(this, Root, Bar, new SizeInt32(1080, 760), new SizeInt32(520, 480), desk.Recorder);
        foreach (var (_, glyph) in s_panes)
        {
            var item = new NavigationViewItem { Icon = new FontIcon { Glyph = glyph } };
            _items.Add(item);
            Sidebar.MenuItems.Add(item);
        }
        if (!Motion.IsCalm) Body.ContentTransitions = new TransitionCollection { new EntranceThemeTransition { FromVerticalOffset = 20 } };
        var find = new KeyboardAccelerator { Modifiers = VirtualKeyModifiers.Control, Key = VirtualKey.F };
        find.Invoked += (_, args) =>
        {
            args.Handled = true;
            Seek();
        };
        Root.KeyboardAccelerators.Add(find);
        Root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;

        Speak();
        Turn(pane);
        Root.Loaded += (_, _) =>
        {
            // Until now the sidebar was there whatever the width, or it would slide in while the window opens.
            Sidebar.PaneDisplayMode = NavigationViewPaneDisplayMode.Auto;
            // Otherwise the search field would take the keyboard, and with it all the attention.
            _items[(int)_pane].Focus(FocusState.Programmatic);
        };
        Texts.Changed += OnLanguageChanged;
        desk.Failed += OnFailed;
        Closed += (_, _) =>
        {
            Texts.Changed -= OnLanguageChanged;
            desk.Failed -= OnFailed;
            _page?.Leave();
            _page = null;
        };
    }

    WindowFrame IStudioWindow.Frame => _frame;

    internal SettingsPage? Page => _page;

    internal void Open(Pane pane)
    {
        if (pane != _pane) Turn(pane);
    }

    /// <summary>Opens the page with a setting and shows where it is.</summary>
    internal void Reveal(Entry entry)
    {
        Open(entry.Pane);
        if (_page!.Reveal(entry.Name)) return;
        // Something else has to be chosen first, so the way to it begins there.
        var (door, choice) = DoorTo(entry);
        _page.Reveal(door);
        Tell(Texts.Of("studio.search.needsStyle", T(entry.Name), choice), InfoBarSeverity.Informational);
    }

    /// <summary>Another setting that decides whether this one is there, and what has to be chosen there.</summary>
    private (string Door, string Choice) DoorTo(Entry entry)
    {
        var engine = _desk.Preferences.Get(TranslationKey.Engine);
        return entry switch
        {
            { Styles: [var style, ..] } => ("studio.style.style", T(Catalogue.StyleText(style))),
            { Engines: { } engines } when !engines.Contains(engine) => ("translation.engine", T(Catalogue.EngineText(engines[0]))),
            { Pane: Pane.Translation } when engine == TranslationEngine.Assistant =>
                ("translation.assistant", Texts.Of("translation.assistant.use", _desk.Translation.Assistants.Assistant.Name)),
            { Pane: Pane.Translation } => ("translation.key", T("translation.connect")),
            { Pane: Pane.Recording } => ("movie.format", MovieFormat.H264.DisplayName()),
            // What is left is about the quality of an image.
            _ => ("studio.style.format", ImageFormat.Jpeg.DisplayName()),
        };
    }

    /// <summary>Puts a new page in the place of the one before.</summary>
    internal void Turn(Pane pane)
    {
        _page?.Leave();
        _pane = pane;
        _page = pane switch
        {
            Pane.Shortcuts => new ShortcutsPage(_desk),
            Pane.Capture => new CapturePage(_desk, _frame),
            Pane.Style => new StylePage(_desk, _frame),
            Pane.Recording => new RecordingPage(_desk, _frame),
            Pane.Translation => new TranslationPage(_desk, _frame),
            Pane.Privacy => new PrivacyPage(_desk, _frame),
            Pane.About => new AboutPage(_desk),
            _ => new GeneralPage(_desk),
        };
        Heading.Text = T(Search.Title(pane));
        Notice.IsOpen = false;
        Body.Content = _page;
        Fit();
        if (!Equals(Sidebar.SelectedItem, _items[(int)pane])) Sidebar.SelectedItem = _items[(int)pane];
    }

    /// <summary>Everything outside of the page that has a name.</summary>
    private void Speak()
    {
        Title = T("studio.settings.window");
        Bar.Subtitle = T("studio.settings.title");
        SearchField.PlaceholderText = T("studio.menu.find");
        AutomationProperties.SetName(SearchField, T("studio.menu.find"));
        foreach (var (pane, _) in s_panes) _items[(int)pane].Content = T(Search.Title(pane));
    }

    private void Fit()
    {
        var margin = Body.ActualWidth < Roomy ? 20 : 40;
        Heading.Margin = new Thickness(margin, 8, margin, 16);
        Notice.Margin = new Thickness(margin, 0, margin, 16);
        _page?.Fit(margin, Body.ActualHeight);
    }

    private void OnBodySizeChanged(object sender, SizeChangedEventArgs args) => Fit();

    /// <summary>It is one of the controls on the page that has changed the language, so it has to finish first.</summary>
    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(() =>
    {
        if (_page is null) return;
        var progress = _page.Progress;
        Speak();
        Turn(_pane);
        _page.Progress = progress;
    });

    private void OnFailed(string text) => Tell(text, InfoBarSeverity.Error);

    /// <summary>A line above the page, which screen readers read out.</summary>
    private void Tell(string text, InfoBarSeverity severity)
    {
        Notice.IsOpen = false;
        (Notice.Message, Notice.Severity, Notice.IsOpen) = (text, severity, true);
    }

    // The sidebar

    private void OnSelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (args.SelectedItem is NavigationViewItem item && _items.IndexOf(item) is >= 0 and var index) Open(s_panes[index].Pane);
    }

    private void OnDisplayModeChanged(NavigationView sender, NavigationViewDisplayModeChangedEventArgs args) =>
        Bar.IsPaneToggleButtonVisible = args.DisplayMode != NavigationViewDisplayMode.Expanded;

    private void OnPaneToggleRequested(TitleBar sender, object args) => Sidebar.IsPaneOpen = !Sidebar.IsPaneOpen;

    // Looking for something

    private void Seek()
    {
        Sidebar.IsPaneOpen = true;
        // In a narrow window the field has to appear first.
        DispatcherQueue.TryEnqueue(() => SearchField.Focus(FocusState.Keyboard));
    }

    /// <summary>What somebody sees who has typed this.</summary>
    internal void ShowResults(string query)
    {
        var isOpen = query.Length > 0;
        Sidebar.IsPaneOpen = isOpen || Sidebar.DisplayMode == NavigationViewDisplayMode.Expanded;
        (SearchField.Text, SearchField.ItemsSource, SearchField.IsSuggestionListOpen) = (query, Found.For(query), isOpen);
    }

    private void OnSearchChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs args)
    {
        if (args.Reason == AutoSuggestionBoxTextChangeReason.UserInput) sender.ItemsSource = Found.For(sender.Text);
    }

    private void OnSearchSubmitted(AutoSuggestBox sender, AutoSuggestBoxQuerySubmittedEventArgs args)
    {
        // Who just presses Enter means the first one.
        var found = args.ChosenSuggestion as Found ?? Found.For(sender.Text).FirstOrDefault();
        if (found?.Entry is not { } entry) return;
        (sender.Text, sender.ItemsSource) = ("", null);
        if (Sidebar.DisplayMode != NavigationViewDisplayMode.Expanded) Sidebar.IsPaneOpen = false;
        Reveal(entry);
    }
}
