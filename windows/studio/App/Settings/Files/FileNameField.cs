using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Saving;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Files;

/// <summary>The template for the names of files, its parts as buttons, and an example of what comes of it.</summary>
internal sealed partial class FileNameField : Compound
{
    private readonly PreferenceModel _preferences;
    private readonly DateTime _opened = DateTime.Now;
    private readonly string _standard = T("file.defaultTemplate");
    private readonly TextBox _field;
    private readonly TextBlock _example = Words("", "NoteStyle");

    /// <summary>Whether the keyboard is in the field, which must not change by itself then.</summary>
    private bool _isTyping;

    public FileNameField(PreferenceModel preferences)
    {
        _preferences = preferences;
        _field = new TextBox { PlaceholderText = _standard, MaxLength = 200, IsSpellCheckEnabled = false };
        AutomationProperties.SetName(_field, T("studio.capture.name"));
        // Also comes when the setting is what has changed, and then this changes nothing.
        _field.TextChanged += (_, _) => _preferences.Set(Key.FileName, FileNameTemplate.Stored(_field.Text, _standard));
        _field.GotFocus += (_, _) => _isTyping = true;
        _field.LostFocus += (_, _) =>
        {
            _isTyping = false;
            // An empty field means the usual name, so that is what it shows as soon as the user has left it.
            Show();
        };

        var tokens = new FlowPanel();
        foreach (var token in FileNameTemplate.Tokens)
        {
            var name = T($"studio.token.{token}");
            var button = TextButton(name, () => Insert($"{{{token}}}"));
            AutomationProperties.SetName(button, Texts.Of("studio.capture.name.insert", name));
            tokens.Children.Add(button);
        }
        Content = Column(10, _field, tokens, _example);
        Show();
    }

    /// <summary>The template has changed, or something else that shows in the example.</summary>
    public void Show()
    {
        var template = Shown;
        if (!_isTyping && _field.Text != template) _field.Text = template;
        var example = FileNameTemplate.Example(template, _opened, "Microsoft Edge", _preferences.Get(Key.Format));
        _example.Text = Texts.Of("studio.capture.name.example", example);
    }

    private string Shown => FileNameTemplate.Shown(_preferences.Get(Key.FileName), _standard);

    private void Insert(string token)
    {
        var (start, length) = (_field.SelectionStart, _field.SelectionLength);
        // Nobody has put the cursor anywhere yet.
        if (_field.FocusState == FocusState.Unfocused && start == 0 && length == 0) start = _field.Text.Length;
        _field.Text = _field.Text.Remove(start, length).Insert(start, token);
        _field.Focus(FocusState.Programmatic);
        _field.SelectionStart = start + token.Length;
    }
}
