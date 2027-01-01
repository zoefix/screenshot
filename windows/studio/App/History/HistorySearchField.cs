using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Screenshot.Studio.History;

/// <summary>The field at the top of the window in which somebody looks for captures. They are found while typing.</summary>
internal sealed class HistorySearchField
{
    /// <summary>Nobody types faster than that, and looking through everything takes a moment.</summary>
    private static readonly TimeSpan s_pause = TimeSpan.FromMilliseconds(120);

    private readonly DispatcherQueueTimer _clock;

    /// <summary>Halfway through a character of an input method, nothing would be found.</summary>
    private bool _isComposing;
    private bool _isListening;
    private string _said = "";

    public HistorySearchField()
    {
        Control = new AutoSuggestBox { QueryIcon = new FontIcon { Glyph = "\uE721" }, VerticalAlignment = VerticalAlignment.Center };
        _clock = Control.DispatcherQueue.CreateTimer();
        (_clock.Interval, _clock.IsRepeating) = (s_pause, false);
        _clock.Tick += (_, _) => Say();
        Control.TextChanged += (_, args) =>
        {
            if (args.Reason == AutoSuggestionBoxTextChangeReason.UserInput) _clock.Start();
        };
        Control.QuerySubmitted += (_, _) =>
        {
            Say();
            Left?.Invoke();
        };
        Control.PreviewKeyDown += OnKeyDown;
        Control.Loaded += (_, _) => Listen();
    }

    /// <summary>Somebody looks for something else.</summary>
    public event Action<string>? Changed;

    /// <summary>Somebody is done with looking, and the keyboard goes to what was found.</summary>
    public event Action? Left;

    public AutoSuggestBox Control { get; }

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        Control.PlaceholderText = T("studio.search.prompt");
        AutomationProperties.SetName(Control, T("history.find"));
        ToolTipService.SetToolTip(Control, $"{T("history.find")} (Ctrl+F)");
    }

    /// <summary>Shows what is being looked for, if somebody else has changed that.</summary>
    public void Show(string query)
    {
        if (query == _said) return;
        (_said, Control.Text) = (query, query);
    }

    private void OnKeyDown(object sender, KeyRoutedEventArgs args)
    {
        if (_isComposing) return;
        switch (args.Key)
        {
            case VirtualKey.Down:
                Left?.Invoke();
                args.Handled = true;
                break;
            case VirtualKey.Escape:
                if (Control.Text.Length == 0)
                {
                    Left?.Invoke();
                }
                else
                {
                    Control.Text = "";
                    Say();
                }
                args.Handled = true;
                break;
        }
    }

    private void Say()
    {
        _clock.Stop();
        if (_isComposing || Control.Text == _said) return;
        _said = Control.Text;
        Changed?.Invoke(_said);
    }

    /// <summary>Only the field inside knows when somebody uses an input method.</summary>
    private void Listen()
    {
        if (_isListening || FieldIn(Control) is not { } field) return;
        _isListening = true;
        field.TextCompositionStarted += (_, _) => _isComposing = true;
        field.TextCompositionEnded += (_, _) =>
        {
            _isComposing = false;
            _clock.Start();
        };
    }

    private static TextBox? FieldIn(DependencyObject parent)
    {
        for (var index = 0; index < VisualTreeHelper.GetChildrenCount(parent); index++)
        {
            var child = VisualTreeHelper.GetChild(parent, index);
            if ((child as TextBox) is { } field) return field;
            if (FieldIn(child) is { } found) return found;
        }
        return null;
    }
}
