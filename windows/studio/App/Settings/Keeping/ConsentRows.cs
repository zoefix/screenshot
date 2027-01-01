using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Keeping;

/// <summary>The services and assistants that may get captures, each with the way to take that back.</summary>
internal sealed class ConsentRows(Desk desk)
{
    private SettingGroup? _group;

    /// <summary>From now on the rows are in this group. Nobody has to open it to see that there are some.</summary>
    public void Connect(SettingGroup group, Binder binder)
    {
        _group = group;
        binder.Follow(Show, TranslationKey.Consent);
        group.Expander.IsExpanded = ModelConsent.Of(desk.Preferences).Hosts.Count > 0;
    }

    private void Show()
    {
        var hosts = ModelConsent.Of(desk.Preferences).Hosts;
        if (hosts.Count > 0)
        {
            _group!.Fill([.. hosts.Select(Row)]);
            return;
        }
        var none = Words(T("history.pane.excluded.none"), "ReadingStyle");
        none.Margin = new Thickness(56, 14, 16, 16);
        _group!.Fill([none]);
    }

    private FrameworkElement Row(string host)
    {
        // A computer goes by its own name, and an assistant by the company that it thinks at.
        var assistant = desk.Translation.Guide.Facts.Assistants.FirstOrDefault(one => one.Consent == host);
        var name = assistant is null ? host : $"{assistant.Name} ({assistant.Company})";
        var stop = TextButton(T("studio.privacy.models.stop"), () => ModelConsent.Remove(desk.Preferences, host));
        AutomationProperties.SetName(stop, $"{T("studio.privacy.models.stop")}: {name}");
        return SettingGroup.Line(Sign(assistant is null ? "\uE753" : "\uE99A"), Words(name), stop);
    }
}
