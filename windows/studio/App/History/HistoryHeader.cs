using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>Above the captures: how many there are, what can be done with those that are selected, and which program they are from.</summary>
internal sealed partial class HistoryHeader : Compound
{
    /// <summary>What people do with captures most of the time. Everything else is in the menu.</summary>
    private static readonly HistoryAction[] s_usual =
    [
        HistoryAction.Edit, HistoryAction.Copy, HistoryAction.Read, HistoryAction.Translate, HistoryAction.Pin, HistoryAction.Save,
        HistoryAction.Delete,
    ];

    private readonly HistoryModel _model;
    private readonly TextBlock _title = Words("", "HeadingStyle");
    private readonly TextBlock _count = Words("", "ReadingStyle");
    private readonly StackPanel _tools = Row(2);
    private readonly Dictionary<HistoryAction, Button> _buttons = [];
    private readonly MenuFlyout _menu = new() { Placement = FlyoutPlacementMode.BottomEdgeAlignedRight };
    private readonly TextBlock _app = Words("");
    private readonly DropDownButton _filter;

    public HistoryHeader(HistoryModel model)
    {
        _model = model;
        _count.VerticalAlignment = VerticalAlignment.Bottom;
        _count.Margin = new Thickness(0, 0, 0, 5);
        _count.TextWrapping = TextWrapping.NoWrap;
        (_app.TextWrapping, _app.TextTrimming, _app.MaxWidth) = (TextWrapping.NoWrap, TextTrimming.CharacterEllipsis, 130);
        // The items are made when the menu opens, so they are always right.
        _menu.Opening += (_, _) => Fill();
        _filter = new DropDownButton { Content = Row(8, Sign("\uE71C", "SmallSignStyle"), _app), Flyout = _menu };
        var right = Row(12, _tools, _filter);
        right.VerticalAlignment = VerticalAlignment.Center;
        Content = Ends(Row(12, _title, _count), right);
    }

    /// <summary>Somebody wants to do something with what is selected.</summary>
    public event Action<HistoryAction>? Wanted;

    /// <summary>Somebody wants to see the captures of one program only, or of all.</summary>
    public event Action<string?>? AppChosen;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        _title.Text = T("studio.pane.history");
        _tools.Children.Clear();
        _buttons.Clear();
        foreach (var action in s_usual)
        {
            var button = CaptureButtons.Sign(action, one => Wanted?.Invoke(one));
            _buttons[action] = button;
            _tools.Children.Add(button);
        }
        Show();
    }

    /// <summary>The captures have changed, or those that are selected.</summary>
    public void Show()
    {
        _count.Text = Summary();
        var count = _model.Selection.Count;
        // Nothing can be done with nothing, and then the window is calmer without them.
        _tools.Visibility = count > 0 ? Visibility.Visible : Visibility.Collapsed;
        foreach (var (action, button) in _buttons) button.IsEnabled = action.Takes(count);
        var app = _model.Filter.App;
        _app.Text = app ?? T("history.filter.all");
        _filter.Visibility = _model.Apps.Count > 1 || app is not null ? Visibility.Visible : Visibility.Collapsed;
        // Nothing but its color would say that it is in use.
        AutomationProperties.SetName(_filter, $"{T("history.filter")}: {_app.Text}");
        ToolTipService.SetToolTip(_filter, T("history.filter"));
    }

    /// <summary>How many captures there are, were found or are selected.</summary>
    public string Summary()
    {
        if (_model.Days is null || _model.Count == 0) return "";
        if (_model.Selection.Count > 1) return Texts.Of("history.selected", Number(_model.Selection.Count));
        if (!_model.Filter.IsEmpty) return _model.Shown.Count == 0 ? "" : Texts.Of("history.found", Number(_model.Shown.Count));
        return HowMany(_model.Count);
    }

    public static string HowMany(int count) => count == 1 ? T("history.count.one") : Texts.Of("history.count", Number(count));

    private static string Number(int count) => count.ToString("N0", Languages.Culture(Texts.Language));

    private void Fill()
    {
        _menu.Items.Clear();
        Add(T("history.filter.all"), null);
        if (_model.Apps.Count > 0) _menu.Items.Add(new MenuFlyoutSeparator());
        foreach (var app in _model.Apps) Add(app, app);

        void Add(string name, string? app)
        {
            var item = new ToggleMenuFlyoutItem { Text = name, IsChecked = app == _model.Filter.App };
            item.Click += (_, _) => AppChosen?.Invoke(app);
            _menu.Items.Add(item);
        }
    }
}
