using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Updating;

/// <summary>A bar for the download and for the installation, which is too short to be measured.</summary>
internal sealed partial class UpdateProgress : Compound
{
    private readonly TextBlock _text = Words("", "ReadingStyle");
    private readonly TextBlock _note = Words("", "NoteStyle");
    private readonly ProgressBar _bar = new() { Maximum = 1 };

    public UpdateProgress()
    {
        AutomationProperties.SetAccessibilityView(_text, AccessibilityView.Raw);
        Content = Column(8, _text, _bar, _note);
    }

    /// <param name="share">From 0 to 1, or nothing where nobody knows.</param>
    public void Show(double? share)
    {
        _text.Text = share is { } done ? UpdateWords.Downloading(done) : T("studio.updates.installing");
        _note.Text = T("studio.updates.installing.note");
        _bar.IsIndeterminate = share is null;
        _bar.Value = share ?? 0;
        AutomationProperties.SetName(_bar, _text.Text);
    }
}
