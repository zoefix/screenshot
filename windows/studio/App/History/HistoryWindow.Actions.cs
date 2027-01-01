using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>What can be done with captures, and what the user is told about it.</summary>
internal sealed partial class HistoryWindow
{
    private const string Done = "\uE73E";
    private const string Caution = "\uE7BA";

    /// <summary>Captures go, and what takes their place is not known yet.</summary>
    private bool _isDeleting;

    /// <summary>What an action is about: the capture that is shown large, or those that are selected.</summary>
    private IReadOnlyList<CaptureEntry> Targets => _viewer.Entry is { } entry ? [entry] : [.. _model.Selected];

    internal async void Perform(HistoryAction action)
    {
        var entries = Targets;
        if (!action.Takes(entries.Count)) return;
        try
        {
            switch (action)
            {
                case HistoryAction.Preview when _viewer.Entry is null:
                    View(entries[0]);
                    break;
                case HistoryAction.Preview:
                    EndViewing();
                    break;
                case HistoryAction.Edit:
                    foreach (var entry in entries) _desk.AskFor(WindowKind.Editor, entry.Id);
                    break;
                case HistoryAction.Reveal:
                    await Reveal(entries);
                    break;
                case HistoryAction.Save:
                    await Save(entries);
                    break;
                case HistoryAction.Delete:
                    await AskToDelete(entries);
                    break;
                // The text lights up right in the picture, where a part of it can be selected.
                case HistoryAction.Read when _viewer.Entry is not null:
                    await _viewer.Read();
                    break;
                default:
                    await Order(action, entries);
                    break;
            }
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            _status.Hide();
            Complain(HistoryFailure.Of(""));
        }
    }

    internal void OpenMenu(UIElement place, Point at) =>
        CaptureButtons.Menu(Targets.Count, _viewer.Entry is not null, Perform).ShowAt(place, at);

    // Finished images

    /// <summary>Lets the other program do it.</summary>
    private async Task Order(HistoryAction action, IReadOnlyList<CaptureEntry> entries)
    {
        _status.Work(0, 1, null);
        var result = await _desk.Jobs.Run([.. entries.Select(entry => entry.Id)], action.Job()!.Value);
        _status.Hide();
        if (result.Problem is { } problem) Tell(problem);
        else if (action == HistoryAction.Copy) _status.Tell(T("thumbnail.copied"), Done);
        else if (action == HistoryAction.Read) _status.Tell(T("read.copied"), CaptureButtons.Glyph(action));
        // Everybody can see that the others have worked.
    }

    /// <summary>One after the other, so that everybody sees how far it has come and can stop it. What is done already stays.</summary>
    private async Task Save(IReadOnlyList<CaptureEntry> entries)
    {
        using var stop = new CancellationTokenSource();
        List<string> files = [];
        string? problem = null;
        for (var done = 0; done < entries.Count && problem is null && !stop.IsCancellationRequested; done++)
        {
            _status.Work(done, entries.Count, entries.Count > 1 ? stop.Cancel : null);
            var result = await _desk.Jobs.Run([entries[done].Id], CaptureAction.Save, CancellationToken.None);
            problem = result.Problem;
            files.AddRange(result.Files);
        }
        _status.Hide();
        if (files.Count > 0)
        {
            var folder = FolderOf(files[0]);
            var several = Texts.Of("history.saved", files.Count, folder);
            _status.Tell(files.Count == 1 ? Texts.Of("editor.saved", folder) : several, Done, files);
        }
        if (problem is not null) Tell(problem);
    }

    internal static string FolderOf(string file) => NameOf(Path.GetDirectoryName(file) ?? file);

    /// <summary>The whole path only where there is nothing else, such as for a disk.</summary>
    internal static string NameOf(string folder) => Path.GetFileName(folder.TrimEnd('\\')) is { Length: > 0 } name ? name : folder;

    /// <summary>
    /// The image alone may be shown as such. With marks the file next to it is the original, and nobody should hand on that one by mistake,
    /// so only the folder is shown.
    /// </summary>
    private async Task Reveal(IReadOnlyList<CaptureEntry> entries)
    {
        var store = _desk.Captures;
        var images = await Task.Run(() => entries.Select(entry => store.Files(entry.Id)?.Image).OfType<string>().ToList());
        var isAlone = images.Count == 1 && !entries[0].HasMarks;
        Explorer.Reveal(isAlone ? images : [.. images.Select(Path.GetDirectoryName).OfType<string>()]);
    }

    // Deleting

    private async Task AskToDelete(IReadOnlyList<CaptureEntry> entries)
    {
        if (_desk.Preferences.Get(Key.HistoryAsks))
        {
            var quietly = new CheckBox { Content = T("history.delete.quietly") };
            var title = entries.Count > 1 ? Texts.Of("history.delete.many", entries.Count) : T("history.delete.one");
            var content = Column(16, Words(T("history.delete.note")), quietly);
            if (!await Dialogs.Ask(_root, title, content, T("history.delete"), isHarmless: false)) return;
            if (quietly.IsChecked == true) _desk.Preferences.Set(Key.HistoryAsks, false);
        }
        var ids = entries.Select(entry => entry.Id).ToHashSet();
        _desk.TellOfDeleted(ids);
        var store = _desk.Captures;
        var areGone = await Task.Run(() => store.Remove(ids));
        _isDeleting = true;
        var next = await _model.Forget(ids);
        _isDeleting = false;
        if (_viewer.Entry is null) TakeKeyboard();
        else if (next is null) EndViewing();
        else View(next);
        if (!areGone) Complain(HistoryFailure.Deleting);
        else Speaker.Say(_grid, Texts.Of("access.history.deleted", ids.Count));
    }

    // What the user is told

    /// <summary>About the text of the large capture. Nothing is wrong with that, whatever happens.</summary>
    private void TellOfText(string text) =>
        _status.Tell(T(text), text == "read.copied" ? CaptureButtons.Glyph(HistoryAction.Read) : Caution);

    private void Tell(string problem)
    {
        if (HistoryFailure.IsMinor(problem)) _status.Tell(Desk.Explain(problem), Caution);
        else Complain(HistoryFailure.Of(problem));
    }

    /// <summary>A line above everything, which stays until somebody has read it. Screen readers read it out.</summary>
    internal void Complain(HistoryFailure failure)
    {
        var folder = _desk.Preferences.Get(Key.SaveFolder) is { Length: > 0 } own ? own : _desk.About.SaveFolder;
        _notice.IsOpen = false;
        (_notice.Title, _notice.Message) = (T(failure.Title), Texts.Of(failure.Note, NameOf(folder)));
        _notice.IsOpen = true;
        Fit(_root.ActualWidth);
    }
}
