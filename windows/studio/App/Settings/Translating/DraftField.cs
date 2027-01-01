using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>
/// A field for something that counts as soon as the user is done with it, and not with every letter. Whoever presses a button is done with
/// it as well, and the setup sees to that.
/// </summary>
internal sealed partial class DraftField : Compound, INamedControl
{
    private readonly ModelSetup _setup;
    private readonly Action<string> _keep;

    /// <summary>Always the same one, to recognize it.</summary>
    private readonly Action _finish;
    private readonly TextBox _field;
    private string _owner = "";
    private string _stored = "";

    /// <param name="width">In points.</param>
    /// <param name="keep">Gets what is in the field when the user is done with it. It makes the field show what has become of that.</param>
    public DraftField(ModelSetup setup, double width, Action<string> keep)
    {
        (_setup, _keep) = (setup, keep);
        _finish = Finish;
        _field = new TextBox { Width = width, MaxLength = 2_000, IsSpellCheckEnabled = false };
        _field.TextChanged += (_, _) => Consider();
        _field.LostFocus += (_, _) => Finish();
        Fields.OnEnter(_field, Finish);
        Content = _field;
    }

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetName(_field, name);
        AutomationProperties.SetHelpText(_field, description);
    }

    /// <param name="owner">The service that it is about. What was typed for another one is gone.</param>
    /// <param name="prompt">What counts as long as there is nothing in the field.</param>
    public void Show(string owner, string stored, string prompt)
    {
        _field.PlaceholderText = prompt;
        // What somebody is typing right now stays.
        if ((owner, stored) == (_owner, _stored)) return;
        (_owner, _stored) = (owner, stored);
        _field.Text = stored;
    }

    private void Consider()
    {
        if (_field.Text != _stored) _setup.Draft = _finish;
        else if (_setup.Draft == _finish) _setup.Draft = null;
    }

    private void Finish()
    {
        if (_setup.Draft == _finish) _setup.Draft = null;
        if (_field.Text == _stored) return;
        _keep(_field.Text);
        // What makes no sense was not stored, and what does may be written in another way.
        _field.Text = _stored;
    }
}
