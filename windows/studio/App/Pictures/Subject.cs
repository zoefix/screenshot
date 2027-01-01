using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Editor;
using Screenshot.Studio.Guide;
using Screenshot.Studio.History;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Updating;

namespace Screenshot.Studio.Pictures;

/// <summary>What stands in front of the camera: a window with everything behind it, which can be brought into any state.</summary>
internal sealed partial class Subject : IDisposable
{
    private readonly PretendResident _resident;
    private readonly IStudioWindow _window;

    public Subject(WindowKind kind, PretendResident resident)
    {
        _resident = resident;
        Desk = new Desk(resident);
        resident.Said += Desk.Receive;
        Desk.Receive(resident.About);
        Desk.Receive(resident.Settings);
        Desk.Receive(PretendResident.Formats);
        // Nobody reads anything here, and what the user has copied stays where it is.
        (Desk.Reader, Desk.CopyText) = (new SampleReader(), _ => Task.FromResult(true));
        Desk.Movies = SampleMovie.Tools;
        _window = kind switch
        {
            WindowKind.Guide => new GuideWindow(Desk),
            WindowKind.Update => new UpdateWindow(Desk),
            WindowKind.History => new HistoryWindow(Desk, SampleCaptures.Time),
            WindowKind.Editor => new EditorWindow(Desk, SampleCaptures.Marked),
            WindowKind.Movie => new MovieWindow(Desk, SampleMovie.Place),
            _ => new SettingsWindow(Desk, Pane.General),
        };
    }

    public Desk Desk { get; }

    public WindowFrame Frame => _window.Frame;

    public SettingsWindow Settings => (SettingsWindow)_window;

    public GuideWindow Guide => (GuideWindow)_window;

    public HistoryWindow History => (HistoryWindow)_window;

    public EditorWindow Editor => (EditorWindow)_window;

    public MovieWindow Movie => (MovieWindow)_window;

    /// <summary>Something that is in the way for one picture only.</summary>
    public IDisposable? Obstacle { get; set; }

    /// <summary>As after a fresh start, whatever the picture before was about.</summary>
    /// <param name="language">The name that it has in the settings.</param>
    public void Begin(string language, params ReadOnlySpan<(Setting Setting, object? Value)> changes)
    {
        Obstacle?.Dispose();
        Obstacle = null;
        Desk.Recorder.Stop();
        Clear();
        _resident.Reset([(Key.Language, language), .. changes]);
        Desk.ForgetConnections("TW");
        Desk.Receive(_resident.Settings);
        Desk.Receive(new ToStudio.TakenKeys([]));
        Desk.Receive(new ToStudio.Update(new UpdateState.Current()));
        if (_window is MovieWindow movie) movie.Reset();
        if (_window is not EditorWindow editor) return;
        // Somebody has drawn on it for the picture before. It opens anew with the settings of this one.
        editor.Forget();
        SampleCaptures.Renew(Desk.About.History, SampleCaptures.Marked);
        editor.Reset();
    }

    /// <summary>Closes everything that lies on the window.</summary>
    private void Clear()
    {
        Dialogs.Dismiss();
        if (_window is SettingsWindow settings) settings.ShowResults("");
        if (_window is HistoryWindow history) history.Reset();
        foreach (var popup in VisualTreeHelper.GetOpenPopupsForXamlRoot(Frame.Root.XamlRoot))
        {
            if (popup.Child is not ContentDialog) popup.IsOpen = false;
        }
    }

    public void Dispose()
    {
        Obstacle?.Dispose();
        _resident.Said -= Desk.Receive;
        _window.Frame.Window.Close();
    }
}
