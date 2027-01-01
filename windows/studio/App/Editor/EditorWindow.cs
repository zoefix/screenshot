using System.Globalization;
using Microsoft.UI.Xaml;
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
/// One capture in a window of its own. This is the place of the editor: until there is one, the window shows the finished capture, and what
/// draws on it will take the place of the viewer.
/// </summary>
internal sealed partial class EditorWindow : Window, IStudioWindow
{
    private readonly Desk _desk;
    private readonly string _capture;
    private readonly TitleBar _bar = Bar();
    private readonly FinishedFiles _finished;
    private readonly CaptureViewer _viewer;
    private readonly HistoryPlaceholder _nothing = new();
    private CaptureEntry? _entry;

    /// <param name="capture">The identifier of the one that it is about.</param>
    public EditorWindow(Desk desk, string capture)
    {
        (_desk, _capture) = (desk, capture);
        _finished = new FinishedFiles(desk.Jobs, FileCleaner.Delete);
        _viewer = new CaptureViewer(desk, _finished, hasTools: false);
        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition());
        foreach (var part in new FrameworkElement[] { _bar, _viewer, _nothing })
        {
            root.Children.Add(part);
            if (part != _bar) Grid.SetRow(part, 1);
        }
        Content = root;
        Frame = new WindowFrame(this, root, _bar, new SizeInt32(1080, 760), new SizeInt32(640, 460), desk.Recorder);

        Speak();
        Texts.Changed += Speak;
        Closed += (_, _) =>
        {
            Texts.Changed -= Speak;
            _viewer.Close();
            _finished.Clear();
        };
        Open();
    }

    public WindowFrame Frame { get; }

    private async void Open()
    {
        using var busy = PictureLoader.Expect();
        try
        {
            var store = _desk.Captures;
            _entry = await Task.Run(() => store.Entry(_capture));
        }
        // Then there is none.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        Speak();
        if (_entry is null) _nothing.Show("\uE7BA", "editor.failed", "history.preview.failed.note");
        else _viewer.TakeKeyboard();
    }

    /// <summary>Says everything anew, in the language that it is now.</summary>
    private void Speak()
    {
        Title = _entry?.Name(T) ?? T("studio.menu.edit");
        _bar.Subtitle = Title;
        _viewer.Speak();
        if (_entry is not { } entry) return;
        var dates = new HistoryDates(
            Texts.Language, HistoryDates.Shows24Hours(CultureInfo.CurrentCulture), DateTimeOffset.UtcNow, TimeZoneInfo.Local, T);
        _viewer.Show(entry, 0, dates, hasPrevious: false, hasNext: false);
    }
}
