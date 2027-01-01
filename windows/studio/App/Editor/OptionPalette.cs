using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>What can be chosen for the tool, or for the mark that is selected. Each of the options is a row of choices.</summary>
internal sealed partial class OptionPalette : Compound
{
    private readonly StackPanel _row = Row(0);
    private readonly List<ChoiceRow> _choices = [];
    private IReadOnlyList<EditorOption> _shown = [];
    private bool _hidesSecrets;

    public OptionPalette()
    {
        Content = new Border { Style = Look("FloatingStyle"), Padding = new Thickness(4), Child = _row };
        (HorizontalAlignment, Visibility) = (HorizontalAlignment.Center, Visibility.Collapsed);
    }

    /// <summary>Somebody has chosen something. Gets the names of the option and of the choice.</summary>
    public event Action<string, string>? Chosen;

    /// <summary>Somebody wants to have everything covered that looks private.</summary>
    public event Action? SecretsWanted;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        AutomationProperties.SetName(this, T("marks.options"));
        Fill(_shown);
    }

    /// <param name="hidesSecrets">It is about the tool that covers things.</param>
    public void Show(IReadOnlyList<EditorOption> options, bool hidesSecrets)
    {
        Visibility = options.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        // The buttons stay as long as they can, because one of them may have the keyboard.
        var isSame = hidesSecrets == _hidesSecrets && IsSame(options, _shown);
        _hidesSecrets = hidesSecrets;
        if (!isSame) Fill(options);
        _shown = options;
        foreach (var (row, option) in _choices.Zip(options)) row.Index = option.Choices.TakeWhile(choice => !choice.IsChosen).Count();
    }

    private static bool IsSame(IReadOnlyList<EditorOption> some, IReadOnlyList<EditorOption> others) =>
        some.Count == others.Count && some.Zip(others).All(pair => pair.First.Id == pair.Second.Id
            && pair.First.Choices.Select(choice => choice.Id).SequenceEqual(pair.Second.Choices.Select(choice => choice.Id)));

    private void Fill(IReadOnlyList<EditorOption> options)
    {
        _row.Children.Clear();
        _choices.Clear();
        foreach (var option in options)
        {
            var row = new ChoiceRow { ColumnSpacing = 2 };
            ((INamedControl)row).Introduce(T("marks.options"), "");
            foreach (var choice in option.Choices)
            {
                row.Add(PictureOf(choice), Look(choice.Color is null ? "OptionStyle" : "ColorStyle"), NameOf(choice));
            }
            row.Index = option.Choices.TakeWhile(choice => !choice.IsChosen).Count();
            row.Chosen += index => Chosen?.Invoke(option.Id, option.Choices[index].Id);
            if (_choices.Count > 0) _row.Children.Add(Divider());
            _choices.Add(row);
            _row.Children.Add(row);
        }
        if (!_hidesSecrets) return;
        _row.Children.Add(Divider());
        _row.Children.Add(SecretsButton());
    }

    private static Border Divider() => new() { Style = Look("DividerStyle") };

    private Button SecretsButton()
    {
        var button = TextButton("", () => SecretsWanted?.Invoke(), "SubtleButtonStyle");
        (button.Content, button.Padding) = (MarkPictures.Of(MarkIcons.Symbol("secrets")), default);
        (button.Width, button.Height, button.AllowFocusOnInteraction) = (30, 28, false);
        Tips.Set(button, T("secrets.find"), null);
        return button;
    }

    private static FrameworkElement PictureOf(EditorChoice choice)
    {
        if (choice.Color is { } color)
        {
            return new Border { Style = Look("ColorDotStyle"), Background = new SolidColorBrush(MarkColors.Of(color)) };
        }
        if (choice.Symbol is { } symbol) return MarkPictures.Of(MarkIcons.Symbol(symbol));
        if (choice.Dot is { } width) return MarkPictures.Dot(width);
        var text = choice.Text ?? "";
        // A picture among the letters is larger than they are.
        return MarkPictures.Letters(text, char.IsAscii(text.FirstOrDefault('1')) ? 12 : 15);
    }

    private static string NameOf(EditorChoice choice) => (choice.Name, choice.Amount) switch
    {
        ({ } name, { } amount) => Texts.Of(name, amount),
        ({ } name, null) => T(name),
        _ => choice.Text ?? "",
    };
}
