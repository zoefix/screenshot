using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Windows.Storage.Pickers;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Saving;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Files;

/// <summary>The buttons that change the folder for screenshots.</summary>
internal sealed partial class FolderControl : Compound, INamedControl
{
    private readonly Desk _desk;
    private readonly WindowFrame _frame;
    private readonly Button _reset;
    private readonly Button _choose;

    public FolderControl(Desk desk, WindowFrame frame)
    {
        (_desk, _frame) = (desk, frame);
        _reset = TextButton(T("studio.capture.folder.reset"), () => _desk.Preferences.Reset(Key.SaveFolder));
        _choose = TextButton(T("studio.capture.folder.choose"), Choose);
        var row = new FlowPanel();
        row.Children.Add(_reset);
        row.Children.Add(_choose);
        Content = row;
    }

    private SaveFolder Folder => new(_desk.Preferences.Get(Key.SaveFolder), _desk.About.SaveFolder);

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetHelpText(_reset, name);
        AutomationProperties.SetHelpText(_choose, $"{name}: {Folder.Path}");
    }

    /// <summary>Shows on the card which folder it is, and what is wrong with it.</summary>
    public void Show(SettingCard card)
    {
        var folder = Folder;
        _reset.Visibility = folder.IsUsual ? Visibility.Collapsed : Visibility.Visible;
        card.Description = folder.Path;
        card.Caution = folder.IsMissing ? T("studio.capture.folder.missing") : "";
    }

    private async void Choose()
    {
        _choose.IsEnabled = false;
        try
        {
            var folder = Folder;
            var picker = new FolderPicker(_frame.Window.AppWindow.Id)
            {
                Title = T("studio.capture.folder.message"), CommitButtonText = T("studio.capture.folder.use"),
                SuggestedStartLocation = PickerLocationId.PicturesLibrary,
            };
            if (Directory.Exists(folder.Path)) picker.SuggestedStartFolder = folder.Path;
            if (await picker.PickSingleFolderAsync() is not { Path: { Length: > 0 } picked }) return;
            if (folder.Stored(picked) is { } stored)
            {
                _desk.Preferences.Set(Key.SaveFolder, stored);
                return;
            }
            var name = Path.GetFileName(Path.TrimEndingDirectorySeparator(picked));
            await Dialogs.Tell(
                this, Texts.Of("studio.capture.folder.locked", name.Length > 0 ? name : picked), T("studio.capture.folder.locked.note"));
        }
        catch (Exception error)
        {
            // The folder stays the one that it was, and everybody can see that.
            Trouble.Note(error);
        }
        finally
        {
            _choose.IsEnabled = true;
        }
    }
}
