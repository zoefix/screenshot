using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>What can be done with captures, as buttons and as a menu.</summary>
internal static class CaptureButtons
{
    public static string Glyph(HistoryAction action) => action switch
    {
        HistoryAction.Preview => "\uE890",
        HistoryAction.Edit => "\uE70F",
        HistoryAction.Copy => "\uE8C8",
        HistoryAction.Read => "\uE8D2",
        HistoryAction.Translate => "\uE8C1",
        HistoryAction.Pin => "\uE718",
        HistoryAction.Save => "\uE74E",
        HistoryAction.Reveal => "\uE838",
        HistoryAction.Delete => "\uE74D",
        _ => "",
    };

    /// <summary>The keys as a menu shows them, such as Ctrl+C.</summary>
    public static string Keys(HistoryAction action) => KeyCaps.Spoken(action.Keys().Select(key => Texts.Find(key) ?? key));

    /// <summary>A sign, whose tip tells what it does and which key does the same.</summary>
    public static Button Sign(HistoryAction action, Action<HistoryAction> perform)
    {
        var (name, keys) = (T(action.Title()), Keys(action));
        var button = SignButton(Glyph(action), name, () => perform(action));
        button.Content = Parts.Sign(Glyph(action), "ToolSignStyle");
        ToolTipService.SetToolTip(button, keys.Length > 0 ? $"{name} ({keys})" : name);
        if (keys.Length > 0) AutomationProperties.SetAcceleratorKey(button, keys);
        return button;
    }

    /// <param name="count">Of the captures that it is about.</param>
    /// <param name="isLarge">It is about the one that is shown large already.</param>
    public static MenuFlyout Menu(int count, bool isLarge, Action<HistoryAction> perform)
    {
        var menu = new MenuFlyout();
        if (!isLarge) Add(HistoryAction.Preview);
        Add(HistoryAction.Edit);
        menu.Items.Add(new MenuFlyoutSeparator());
        Add(HistoryAction.Copy);
        Add(HistoryAction.Read);
        Add(HistoryAction.Translate);
        Add(HistoryAction.Pin);
        Add(HistoryAction.Save);
        menu.Items.Add(new MenuFlyoutSeparator());
        Add(HistoryAction.Reveal);
        if (HistoryAction.Stack.Takes(count))
        {
            var combine = new MenuFlyoutSubItem { Text = T("history.combine"), Icon = new FontIcon { Glyph = "\uE7C4" } };
            combine.Items.Add(Item(HistoryAction.Stack));
            combine.Items.Add(Item(HistoryAction.Line));
            menu.Items.Add(combine);
        }
        menu.Items.Add(new MenuFlyoutSeparator());
        Add(HistoryAction.Delete);
        return menu;

        void Add(HistoryAction action) => menu.Items.Add(Item(action));

        MenuFlyoutItem Item(HistoryAction action)
        {
            var item = new MenuFlyoutItem { Text = T(action.Title()), IsEnabled = action.Takes(count) };
            if (Glyph(action) is { Length: > 0 } glyph) item.Icon = new FontIcon { Glyph = glyph };
            if (Keys(action) is { Length: > 0 } keys) item.KeyboardAcceleratorTextOverride = keys;
            item.Click += (_, _) => perform(action);
            return item;
        }
    }
}
