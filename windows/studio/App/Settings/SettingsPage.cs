using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings;

/// <summary>
/// A page of the settings: cards in a column. It is made anew when the language changes, and thrown away when it is left.
/// </summary>
internal abstract partial class SettingsPage : Compound
{
    private const double Widest = 1000;
    private const double Gap = 4;

    private readonly List<Place> _places = [];
    private readonly List<SettingGroup> _groups = [];
    private readonly StackPanel _column = new() { MaxWidth = Widest, Spacing = Gap };

    /// <summary>Where cards go at the moment.</summary>
    private StackPanel _part;

    /// <summary>The number of the card that has had the keyboard last, or -1.</summary>
    private int _used = -1;

    protected SettingsPage(Desk desk)
    {
        Desk = desk;
        Binder = new Binder(desk.Preferences);
        _part = _column;
        Scroller = new ScrollViewer { Content = _column };
        var whole = new Grid();
        whole.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        whole.RowDefinitions.Add(new RowDefinition());
        whole.Children.Add(Head);
        whole.Children.Add(Scroller);
        Grid.SetRow(Scroller, 1);
        Content = whole;
        _column.GotFocus += (_, args) => _used = PlaceAround(args.OriginalSource as DependencyObject);
    }

    /// <summary>What moves when there is more on the page than fits.</summary>
    internal ScrollViewer Scroller { get; }

    /// <summary>How far down somebody is, and at which card. The same page in another language continues there.</summary>
    internal (double Offset, int Card) Progress
    {
        get => (Scroller.VerticalOffset, _used);
        set
        {
            UpdateLayout();
            Scroller.ChangeView(null, value.Offset, null, disableAnimation: true);
            if (value.Card >= 0 && value.Card < _places.Count) TakeKeyboard(_places[value.Card].Element);
        }
    }

    /// <summary>What stays where it is above everything that scrolls.</summary>
    protected StackPanel Head { get; } = new() { MaxWidth = Widest, Spacing = Gap };

    // Classes that look after some of the cards use everything that is about cards as well.

    protected internal Desk Desk { get; }

    protected internal Binder Binder { get; }

    protected internal PreferenceModel Preferences => Desk.Preferences;

    /// <summary>The page does not show any more.</summary>
    internal virtual void Leave() => Binder.Dispose();

    /// <summary>Uses the room that the window gives.</summary>
    /// <param name="margin">On the left and on the right.</param>
    /// <param name="height">Of the page.</param>
    internal virtual void Fit(double margin, double height)
    {
        // What scrolls away below it keeps the same distance as from any other card.
        Head.Margin = new Thickness(margin, 0, margin, Head.Children.Count > 0 ? Gap : 0);
        _column.Margin = new Thickness(margin, 0, margin, 32);
    }

    /// <summary>Brings a setting into view, and shows for a moment where it is. False when the page does not show it right now.</summary>
    internal bool Reveal(string name)
    {
        if (_places.Find(one => one.Name == name && one.IsVisible) is not { } place) return false;
        if (place.Group is { } group) group.Expander.IsExpanded = true;
        // The page or the group may only just have appeared, and nothing knows yet where it is going to be.
        UpdateLayout();
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            place.Element.StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = 0.3, AnimationDesired = !Motion.IsCalm });
            (place.Element as SettingCard)?.Flash();
            TakeKeyboard(place.Element);
        });
        return true;
    }

    /// <summary>Opens all groups.</summary>
    internal void ExpandAll()
    {
        foreach (var group in _groups) group.Expander.IsExpanded = true;
    }

    /// <summary>Everything from here on appears and disappears together.</summary>
    protected internal StackPanel Part()
    {
        _part = new StackPanel { Spacing = Gap };
        _column.Children.Add(_part);
        return _part;
    }

    /// <summary>A name above the cards that follow.</summary>
    protected internal TextBlock Section(string key)
    {
        var words = Words(T(key), "SectionStyle");
        Add(words);
        return words;
    }

    /// <summary>A card at the end of the page.</summary>
    /// <param name="name">The key of its name.</param>
    /// <param name="note">The key of a line that explains it.</param>
    protected internal SettingCard Card(string name, string glyph, FrameworkElement? control = null, string? note = null)
    {
        var card = Make(name, glyph, control, note);
        Add(card);
        Register(name, card);
        return card;
    }

    /// <summary>A group at the end of the page, with a card at its top.</summary>
    /// <param name="opens">Whoever looks for it wants to see what is in it.</param>
    protected internal SettingGroup Group(
        string name, string glyph, FrameworkElement? control = null, string? note = null, bool opens = false)
    {
        var card = Make(name, glyph, control, note);
        var group = new SettingGroup(card);
        _groups.Add(group);
        Add(group.Expander);
        Register(name, card, opens ? group : null);
        return group;
    }

    /// <summary>A card in a group. It has no sign, because the group has one.</summary>
    protected internal SettingCard Card(SettingGroup group, string name, FrameworkElement? control = null, string? note = null)
    {
        var card = Make(name, "", control, note);
        group.Add(card);
        Register(name, card, group);
        return card;
    }

    /// <summary>Something that is no card.</summary>
    protected internal void Add(FrameworkElement element) => _part.Children.Add(element);

    /// <summary>Lets people look for a card, or for something that takes the place of one, wherever on the page it is.</summary>
    protected internal void Register(string name, FrameworkElement element, SettingGroup? group = null) =>
        _places.Add(new Place(name, element, group, _part));

    private static SettingCard Make(string name, string glyph, FrameworkElement? control, string? note) =>
        new() { Header = T(name), Description = note is null ? "" : T(note), Glyph = glyph, Content = control };

    private static void TakeKeyboard(FrameworkElement element)
    {
        // Among choices it belongs to the one that is chosen.
        var control = element is ChoiceRow { Index: >= 0 and var index } row
            ? row.Buttons[index]
            : FocusManager.FindFirstFocusableElement(element) as Control;
        control?.Focus(FocusState.Programmatic);
    }

    /// <summary>The number of the card that something belongs to, or -1.</summary>
    private int PlaceAround(DependencyObject? part)
    {
        for (; part is not null; part = VisualTreeHelper.GetParent(part))
        {
            if (_places.FindIndex(place => ReferenceEquals(place.Element, part)) is >= 0 and var index) return index;
        }
        return -1;
    }

    /// <summary>Where to find a setting. Two may have the same name, but only one of them shows at a time.</summary>
    /// <param name="Name">The key of its name.</param>
    /// <param name="Group">What has to be open first.</param>
    private sealed record Place(string Name, FrameworkElement Element, SettingGroup? Group, StackPanel Part)
    {
        public bool IsVisible => Element.Visibility == Visibility.Visible && Part.Visibility == Visibility.Visible;
    }
}
