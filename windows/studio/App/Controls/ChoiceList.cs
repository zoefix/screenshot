using Microsoft.UI.Xaml.Controls;

namespace Screenshot.Studio.Controls;

/// <summary>A list that opens on request, and shows the one that is chosen.</summary>
internal sealed class ChoiceList<T>
{
    private readonly Func<T, string> _text;
    private List<(T Choice, string Text)> _offered = [];
    private Action? _later;
    private bool _isShowing;

    /// <param name="text">What people read for each choice.</param>
    public ChoiceList(Func<T, string> text)
    {
        _text = text;
        Control.SelectionChanged += (_, _) =>
        {
            if (_isShowing || Control.SelectedIndex < 0) return;
            var choice = _offered[Control.SelectedIndex].Choice;
            // Whatever comes of it may change the list, which has to be done with this first.
            Control.DispatcherQueue.TryEnqueue(() => Chosen?.Invoke(choice));
        };
        Control.DropDownClosed += (_, _) =>
        {
            var show = _later;
            _later = null;
            show?.Invoke();
        };
    }

    /// <summary>The user has chosen something.</summary>
    public event Action<T>? Chosen;

    public ComboBox Control { get; } = new() { MinWidth = 180 };

    public void Show(IReadOnlyList<T> choices, T chosen)
    {
        // Nothing moves while somebody is choosing.
        _later = Control.IsDropDownOpen ? () => Show(choices, chosen) : null;
        if (_later is not null) return;
        _isShowing = true;
        List<(T Choice, string Text)> wanted = [.. choices.Select(choice => (choice, _text(choice)))];
        if (!wanted.SequenceEqual(_offered))
        {
            _offered = wanted;
            Control.Items.Clear();
            foreach (var (_, text) in wanted) Control.Items.Add(text);
        }
        Control.SelectedIndex = _offered.FindIndex(one => EqualityComparer<T>.Default.Equals(one.Choice, chosen));
        _isShowing = false;
    }
}
