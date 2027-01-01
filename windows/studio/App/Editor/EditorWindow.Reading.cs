using Microsoft.UI.Dispatching;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>What is written in the image: to copy all of it or a part, and to cover what is private.</summary>
internal sealed partial class EditorWindow
{
    private const string Caution = "\uE7BA";
    private const string Shield = "\uEA18";

    /// <summary>Whoever looks at the image for longer than that may want to have something of its text.</summary>
    private static readonly TimeSpan s_glance = TimeSpan.FromMilliseconds(500);

    private readonly DispatcherQueueTimer _rest = DispatcherQueue.GetForCurrentThread().CreateTimer();
    private EditorText? _words;

    private void ConnectReading()
    {
        (_rest.Interval, _rest.IsRepeating) = (s_glance, false);
        _rest.Tick += (_, _) => Glance();
        _canvas.Copied += Copy;
        _canvas.Corners = () => _model is { } model && _entry is { } entry
            ? PicturePlan.CornersOf(
                entry, model.State.Width, model.State.Height, OutputLook.Of(StyleSettings.Of(_desk.Preferences), model.Style))
            : 0;
        _options.SecretsWanted += CoverSecrets;
    }

    /// <summary>A long image takes seconds to read, so that waits until somebody asks for it.</summary>
    private void Rest()
    {
        _rest.Stop();
        if (_words is { IsWorthReading: true } && _entry is { Kind: not CaptureKind.Long }) _rest.Start();
    }

    private async void Glance()
    {
        if (_words is not { IsWorthReading: true } words) return;
        try
        {
            await words.Read();
        }
        // Nobody has asked for it, so nobody has to hear about that.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }

    /// <summary>Copies all of the text and lights it up, or gives the image its light back.</summary>
    internal async void Light()
    {
        if (_words is not { } words) return;
        using var busy = PictureLoader.Expect();
        string? told;
        try
        {
            told = await words.Light(_desk.CopyText);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            words.Reader.IsLit = false;
            told = "read.failed";
        }
        // Somebody may have closed the window meanwhile.
        if (told is not null && words == _words) TellOfText(told);
    }

    private async void Copy(string text) => TellOfText(await _desk.CopyText(text) ? "read.copied" : "studio.problem.unknown");

    /// <param name="text">The key of a text. Nothing is wrong with the image, whatever it says.</param>
    private void TellOfText(string text)
    {
        if (!_isClosed) _status.Tell(T(text), text == "read.copied" ? CaptureButtons.Glyph(HistoryAction.Read) : Caution);
    }

    /// <summary>It may miss some, so the user is always asked to look again.</summary>
    private async void CoverSecrets()
    {
        if (_words is not { IsSearching: false } words) return;
        _status.Work(T("secrets.busy"));
        int? count = null;
        try
        {
            count = await words.CoverSecrets();
        }
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        if (_isClosed) return;
        // The capture was opened again, and this was about the old one.
        if (words != _words) _status.Hide();
        else if (count is not { } covered) TellOfText("read.failed");
        else _status.Tell(covered == 0 ? T("secrets.none") : Texts.Of("secrets.done", covered), Shield, isImportant: true);
    }

    private void ShowReading() => _header.ShowReading(_words?.Reader.IsLit == true);
}
