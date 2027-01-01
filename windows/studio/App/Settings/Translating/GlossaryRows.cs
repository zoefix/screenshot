using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>
/// Words that are always translated in the same way, or never. The fields for another one come first, and right below them the one that was
/// added last, however many there are.
/// </summary>
internal sealed class GlossaryRows
{
    private readonly PreferenceModel _preferences;
    private readonly TextBox _word = Field(T("translation.glossary.word"));
    private readonly TextBox _translation = Field(T("translation.glossary.kept"));
    private readonly Button _add;
    private readonly StackPanel _list = Column(0);

    /// <summary>In the order of the list.</summary>
    private readonly List<Row> _rows = [];
    private SettingCard? _header;

    public GlossaryRows(PreferenceModel preferences)
    {
        _preferences = preferences;
        AutomationProperties.SetName(_word, T("translation.glossary.word"));
        AutomationProperties.SetName(_translation, T("translation.glossary.translation"));
        _add = TextButton(T("translation.glossary.add"), Add);
        _add.IsEnabled = false;
        _word.TextChanged += (_, _) => _add.IsEnabled = !string.IsNullOrWhiteSpace(_word.Text);
        Fields.OnEnter(_word, Add);
        Fields.OnEnter(_translation, Add);
    }

    /// <summary>From now on the rows are in this group.</summary>
    public void Connect(SettingGroup group, Binder binder)
    {
        _header = group.Header;
        var first = Line(_word, _translation, _add);
        // The header has a line below it already.
        first.BorderThickness = new Thickness(0);
        group.Fill([first, _list]);
        binder.Follow(Show, TranslationKey.Glossary);
    }

    private static TextBox Field(string prompt) => new() { PlaceholderText = prompt, IsSpellCheckEnabled = false, MaxLength = 200 };

    /// <summary>A word, what becomes of it, and something to do. All rows have the same columns.</summary>
    private static Border Line(FrameworkElement word, FrameworkElement translation, FrameworkElement control)
    {
        var line = new Grid { ColumnSpacing = 10 };
        line.ColumnDefinitions.Add(new ColumnDefinition());
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        line.ColumnDefinitions.Add(new ColumnDefinition());
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(72) });
        control.HorizontalAlignment = HorizontalAlignment.Right;
        FrameworkElement[] parts = [word, new FontIcon { Style = Look("ArrowSignStyle") }, translation, control];
        for (var index = 0; index < parts.Length; index++)
        {
            parts[index].VerticalAlignment = VerticalAlignment.Center;
            line.Children.Add(parts[index]);
            Grid.SetColumn(parts[index], index);
        }
        return new Border { Style = Look("GroupLineStyle"), Padding = new Thickness(56, 7, 16, 7), Child = line };
    }

    /// <summary>Only what is different changes, or somebody who types would lose the field below their fingers.</summary>
    private void Show()
    {
        List<GlossaryEntry> entries = [.. Glossary.Of(_preferences).Entries.Reverse()];
        foreach (var gone in _rows.Where(row => entries.TrueForAll(entry => entry.Word != row.Word)).ToList())
        {
            _rows.Remove(gone);
            _list.Children.Remove(gone.Element);
        }
        for (var index = 0; index < entries.Count; index++)
        {
            if (index >= _rows.Count || _rows[index].Word != entries[index].Word)
            {
                var row = new Row(entries[index].Word, Change, Remove);
                _rows.Insert(index, row);
                _list.Children.Insert(index, row.Element);
            }
            _rows[index].Show(entries[index].Translation ?? "");
        }
        if (_header is not null) _header.Caution = "";
    }

    private void Add()
    {
        if (string.IsNullOrWhiteSpace(_word.Text)) return;
        if (Glossary.Put(_preferences, _word.Text, _translation.Text))
        {
            (_word.Text, _translation.Text) = ("", "");
        }
        else if (_header is not null)
        {
            _header.Caution = Texts.Of("translation.glossary.full", Glossary.Of(_preferences).Entries.Count);
        }
        _word.Focus(FocusState.Programmatic);
    }

    private void Change(string word, string translation) => Glossary.Put(_preferences, word, translation);

    private void Remove(string word)
    {
        var index = _rows.FindIndex(row => row.Word == word);
        Glossary.Remove(_preferences, word);
        // The button that was pressed is gone, and the keyboard goes on with its neighbour.
        if (_rows.Count > 0) _rows[Math.Clamp(index, 0, _rows.Count - 1)].TakeKeyboard();
        else _word.Focus(FocusState.Programmatic);
    }

    /// <summary>A word that is in the glossary.</summary>
    private sealed class Row
    {
        private readonly TextBox _field = Field(T("translation.glossary.kept"));
        private readonly Button _remove;
        private readonly Action<string, string> _change;
        private string _stored = "";

        public Row(string word, Action<string, string> change, Action<string> remove)
        {
            (Word, _change) = (word, change);
            AutomationProperties.SetName(_field, Texts.Of("access.glossary.translation", word));
            _field.LostFocus += (_, _) => Finish();
            Fields.OnEnter(_field, Finish);
            _remove = SignButton("\uE711", Texts.Of("translation.glossary.remove", word), () => remove(word));
            Element = Line(Words(word), _field, _remove);
        }

        public string Word { get; }

        public FrameworkElement Element { get; }

        public void Show(string translation)
        {
            if (translation == _stored) return;
            _field.Text = _stored = translation;
        }

        public void TakeKeyboard() => _remove.Focus(FocusState.Programmatic);

        private void Finish()
        {
            // A row that is gone loses the keyboard as well, and must not bring its word back.
            if (_field.Text == _stored || Element.Parent is null) return;
            _change(Word, _field.Text);
            // What is stored may have fewer spaces, or be a little shorter.
            _field.Text = _stored;
        }
    }
}
