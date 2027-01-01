using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Screenshot.Studio.Controls;

/// <summary>
/// Choices next to each other, one of which is chosen. The Tab key stops once for all of them, at the one that is chosen, and the arrow
/// keys choose, as everywhere in Windows.
/// </summary>
public sealed partial class ChoiceRow : Grid, INamedControl
{
    private readonly List<RadioButton> _buttons = [];
    private readonly HashSet<int> _doors = [];
    private string _name = "";
    private bool _isShowing;

    /// <summary>One of the arrow keys is down.</summary>
    private bool _isWalking;

    public ChoiceRow()
    {
        TabFocusNavigation = KeyboardNavigationMode.Once;
        GettingFocus += OnGettingFocus;
    }

    /// <summary>The user has chosen another one.</summary>
    internal event Action<int>? Chosen;

    internal IReadOnlyList<RadioButton> Buttons => _buttons;

    /// <summary>Whether they are below each other, each as wide as there is room.</summary>
    internal bool IsColumn { get; init; }

    /// <summary>How many of them are next to each other at most.</summary>
    internal int PerRow { get; init; } = int.MaxValue;

    /// <summary>The number of the one that is chosen, or -1.</summary>
    internal int Index
    {
        get => _buttons.FindIndex(button => button.IsChecked == true);
        set
        {
            _isShowing = true;
            for (var index = 0; index < _buttons.Count; index++) _buttons[index].IsChecked = index == value;
            _isShowing = false;
        }
    }

    void INamedControl.Introduce(string name, string description)
    {
        _name = name;
        foreach (var button in _buttons) AutomationProperties.SetHelpText(button, name);
    }

    /// <param name="content">What it shows. Everything but a text needs a name.</param>
    internal void Add(object content, Style style, string? name = null)
    {
        var index = _buttons.Count;
        var button = new RadioButton { Content = content, Style = style };
        if (name is not null)
        {
            AutomationProperties.SetName(button, name);
            ToolTipService.SetToolTip(button, name);
        }
        AutomationProperties.SetHelpText(button, _name);
        AutomationProperties.SetPositionInSet(button, index + 1);
        button.Checked += (_, _) =>
        {
            if (!_isShowing) Chosen?.Invoke(index);
        };
        button.GotFocus += (_, _) =>
        {
            // Walking there with the arrow keys is choosing.
            if (button.FocusState == FocusState.Keyboard && _isWalking && !_doors.Contains(index)) button.IsChecked = true;
        };
        button.PreviewKeyDown += (_, args) =>
            _isWalking = args.Key is VirtualKey.Left or VirtualKey.Right or VirtualKey.Up or VirtualKey.Down;
        button.PreviewKeyUp += (_, _) => _isWalking = false;
        _buttons.Add(button);
        foreach (var other in _buttons) AutomationProperties.SetSizeOfSet(other, _buttons.Count);
        var (row, column) = IsColumn ? (index, 0) : Math.DivRem(index, PerRow);
        if (RowDefinitions.Count <= row) RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        if (ColumnDefinitions.Count <= column)
        {
            ColumnDefinitions.Add(new ColumnDefinition { Width = IsColumn ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
        }
        SetRow(button, row);
        SetColumn(button, column);
        Children.Add(button);
    }

    /// <summary>Whether a choice opens something first. Then walking past it does nothing, and only pressing it chooses.</summary>
    internal void MakeDoor(int index, bool isDoor)
    {
        if (isDoor) _doors.Add(index);
        else _doors.Remove(index);
    }

    private void OnGettingFocus(UIElement sender, GettingFocusEventArgs args)
    {
        var comesFromInside = args.OldFocusedElement is RadioButton old && _buttons.Contains(old);
        if (comesFromInside || args.InputDevice != FocusInputDeviceKind.Keyboard || Index < 0) return;
        if (args.TrySetNewFocusedElement(_buttons[Index])) args.Handled = true;
    }
}
