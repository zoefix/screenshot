using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Notes;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Updating;

/// <summary>What is new, and one button to get it.</summary>
internal sealed partial class UpdateWindow : Window, IStudioWindow
{
    private readonly Desk _desk;
    private readonly TitleBar _bar = Bar();
    private readonly TextBlock _headline = Words("", "SubtitleStyle");
    private readonly TextBlock _versions = Words("", "NoteStyle");
    private readonly ContentControl _middle = new()
    {
        HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch, IsTabStop = false,
    };

    private readonly UpdateProgress _progress = new();
    private readonly Border _problem = new() { Visibility = Visibility.Collapsed };
    private readonly Grid _footer = new() { Style = Look("FooterStyle") };

    /// <summary>The version whose notes are in the window. They stay while it is being downloaded, and nobody loses their place.</summary>
    private News? _news;

    /// <summary>What the window was last about, without how far a download has come.</summary>
    private Type? _stage;

    public UpdateWindow(Desk desk)
    {
        _desk = desk;
        var root = Fill();
        Content = root;
        Frame = new WindowFrame(this, root, _bar, new SizeInt32(600, 660), new SizeInt32(460, 480), desk.Recorder);
        var escape = new KeyboardAccelerator { Key = VirtualKey.Escape };
        escape.Invoked += (_, args) =>
        {
            args.Handled = true;
            Close();
        };
        root.KeyboardAccelerators.Add(escape);
        root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;

        Speak();
        desk.UpdateChanged += OnUpdateChanged;
        Texts.Changed += Speak;
        Closed += (_, _) =>
        {
            desk.UpdateChanged -= OnUpdateChanged;
            Texts.Changed -= Speak;
        };
    }

    public WindowFrame Frame { get; }

    private Grid Fill()
    {
        var words = Column(4, _headline, _versions);
        words.VerticalAlignment = VerticalAlignment.Center;
        var header = new Grid { ColumnSpacing = 16, Margin = new Thickness(24, 8, 24, 20) };
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        header.ColumnDefinitions.Add(new ColumnDefinition());
        header.Children.Add(Emblem(56));
        header.Children.Add(words);
        Grid.SetColumn(words, 1);

        _middle.Margin = new Thickness(24, 0, 24, 20);
        _progress.Margin = _problem.Margin = new Thickness(24, 0, 24, 20);
        FrameworkElement[] rows = [_bar, header, _middle, _progress, _problem, _footer];
        var root = new Grid();
        for (var index = 0; index < rows.Length; index++)
        {
            // The one in the middle takes what is left.
            root.RowDefinitions.Add(new RowDefinition { Height = index == 2 ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
            root.Children.Add(rows[index]);
            Grid.SetRow(rows[index], index);
        }
        return root;
    }

    /// <summary>Says everything anew, in the language that it is now.</summary>
    private void Speak()
    {
        Title = T("studio.updates.window");
        _bar.Subtitle = T("studio.updates.window");
        (_news, _stage) = (null, null);
        Show(_desk.Update);
    }

    private void OnUpdateChanged() => Show(_desk.Update);

    private void Show(UpdateState state)
    {
        if (state is UpdateState.Loading { Share: var share }) _progress.Show(share);
        if (state.GetType() == _stage && state.About == _news) return;
        var isFirst = _stage is null;
        _stage = state.GetType();

        var version = _desk.About.Version;
        var isFailed = state is UpdateState.Failed;
        _headline.Text = state.About is { } news && !isFailed ? UpdateWords.Offer(news) : UpdateWords.Headline(state, version);
        // As long as nobody has looked, the headline is about the version already.
        _versions.Text = state is UpdateState.Unknown ? UpdateWords.LastCheck(_desk.Preferences) : Versions(state.About, version);
        ShowMiddle(state);

        _progress.Visibility = Shown(state is UpdateState.Loading or UpdateState.Installing);
        if (state is UpdateState.Installing) _progress.Show(null);
        var problem = UpdateWords.Explanation(state);
        _problem.Visibility = Shown(problem is not null);
        _problem.Child = problem is null ? null : Caution(problem);
        ShowFooter(state);

        // Whoever has just opened the window hears its name and what has the keyboard, and that is enough.
        if (!isFirst) Speaker.Say(_headline, problem is null ? UpdateWords.Headline(state, version) : $"{_headline.Text}. {problem}");
    }

    private static string Versions(News? news, string version)
    {
        List<string> parts = [Texts.Of("studio.updates.current", version)];
        if (news?.PublishedAt is { } moment) parts.Add(Texts.Of("studio.updates.published", Moments.Day(moment, Texts.Language)));
        if (news is { Size: > 0 }) parts.Add(Moments.Megabytes(news.Size));
        return string.Join(" · ", parts);
    }

    /// <summary>The notes, or a large sign as long as there is nothing to read.</summary>
    private void ShowMiddle(UpdateState state)
    {
        if (state.About is { } news)
        {
            if (news != _news)
            {
                _middle.Content = new Border { Style = Look("TileStyle"), Padding = new Thickness(0), Child = NotesView.Of(news) };
            }
        }
        else if (state is UpdateState.Checking)
        {
            var ring = new ProgressRing { Width = 48, Height = 48 };
            AutomationProperties.SetName(ring, T("studio.updates.checking"));
            _middle.Content = ring;
        }
        else
        {
            var sign = state switch
            {
                UpdateState.Current => Sign(StatusSign.Good),
                UpdateState.Failed => Sign(StatusSign.Caution),
                _ => Sign("\uE895"),
            };
            sign.FontSize = 56;
            _middle.Content = sign;
        }
        _news = state.About;
    }

    // Buttons

    private void ShowFooter(UpdateState state)
    {
        List<Button> left = [], right = [];
        Button? next = null;
        switch (state)
        {
            case UpdateState.Available available:
                left.Add(TextButton(T("studio.updates.skip"), () => Skip(available.News)));
                right.Add(TextButton(T("studio.later"), Close));
                next = Next("studio.updates.install", new FromStudio.InstallUpdate());
                break;
            case UpdateState.Loading:
                right.Add(TextButton(T("action.close"), Close));
                break;
            // Nobody can stop it, and nobody has to wait for long.
            case UpdateState.Installing:
                break;
            case UpdateState.Failed failed:
                var page = Untrusted.ReleasePage(failed.News?.Page ?? "");
                left.Add(TextButton(T("studio.updates.page"), () => Computer.Open(page.AbsoluteUri)));
                right.Add(TextButton(T("studio.later"), Close));
                next = Next("action.retry", failed.News is null ? new FromStudio.CheckForUpdates() : new FromStudio.InstallUpdate());
                break;
            case UpdateState.Checking:
                right.Add(TextButton(T("studio.later"), Close));
                break;
            case UpdateState.Current:
                next = TextButton(T("action.done"), Close, "AccentButtonStyle");
                break;
            default:
                right.Add(TextButton(T("studio.later"), Close));
                next = Next("studio.updates.check", new FromStudio.CheckForUpdates());
                break;
        }
        if (next is not null) right.Add(next);
        _footer.Children.Clear();
        _footer.Children.Add(Ends(Row(8, [.. left]), Row(8, [.. right])));
        _footer.Visibility = Shown(left.Count + right.Count > 0);
        foreach (var button in left.Concat(right)) button.MinWidth = 96;
        // The one that leads on has the keyboard, so Enter is all it takes.
        if (next is { } onward) onward.Loaded += (_, _) => onward.Focus(FocusState.Programmatic);
    }

    private Button Next(string text, FromStudio message) => TextButton(T(text), () => _desk.Send(message), "AccentButtonStyle");

    private void Skip(News news)
    {
        _desk.Send(new FromStudio.SkipVersion(news.Version));
        Close();
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;
}
