using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>
/// JSON for everything about a service that the app knows nothing about. It is checked while somebody types, and only what can be added
/// counts.
/// </summary>
internal sealed partial class ExtrasField : Compound
{
    /// <summary>In characters. The other program takes 4,096 bytes, and a character has up to three of them.</summary>
    private const int Longest = 1_360;

    private readonly Action<string> _keep;
    private readonly TextBox _field = new()
    {
        AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, IsSpellCheckEnabled = false, MaxLength = Longest, MaxHeight = 200,
        PlaceholderText = """{ "service_tier": "flex" }""", FontFamily = new FontFamily("Cascadia Mono, Consolas"),
    };

    /// <summary>Below the field, or what somebody types would move up and down.</summary>
    private readonly Border _problem = new() { Visibility = Visibility.Collapsed };
    private string _owner = "";
    private string _stored = "";

    /// <param name="keep">Gets every text that can be added.</param>
    public ExtrasField(Action<string> keep)
    {
        _keep = keep;
        AutomationProperties.SetName(_field, T("translation.extras"));
        AutomationProperties.SetHelpText(_field, T("translation.extras.note"));
        ScrollViewer.SetVerticalScrollBarVisibility(_field, ScrollBarVisibility.Auto);
        _field.TextChanged += (_, _) => Consider();
        Content = Column(8, _field, _problem);
    }

    /// <param name="owner">The service that it is about.</param>
    public void Show(string owner, string stored)
    {
        // What somebody is typing right now stays, even if it makes no sense yet.
        if ((owner, stored) == (_owner, _stored)) return;
        (_owner, _stored) = (owner, stored);
        if (_field.Text != stored) _field.Text = stored;
    }

    /// <summary>What somebody sees who has typed this.</summary>
    internal void Write(string text)
    {
        _field.Text = text;
        Consider();
    }

    private void Consider()
    {
        var text = _field.Text;
        var check = text == _stored ? new ExtrasCheck(ExtrasState.Fine) : TranslationGuide.Check(text);
        Complain(check.State switch
        {
            ExtrasState.Malformed => T("translation.extras.malformed"),
            ExtrasState.Reserved => Texts.Of("translation.extras.reserved", check.Name),
            _ => "",
        });
        if (check.State != ExtrasState.Fine || text == _stored) return;
        _stored = text;
        _keep(text);
    }

    private void Complain(string problem)
    {
        // Nothing flickers while somebody goes on typing.
        if (problem == AutomationProperties.GetItemStatus(_field)) return;
        _problem.Visibility = problem.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        _problem.Child = problem.Length > 0 ? Caution(problem) : null;
        // Nobody wants to hear that again and again, but whoever asks gets to know it.
        AutomationProperties.SetItemStatus(_field, problem);
    }
}
