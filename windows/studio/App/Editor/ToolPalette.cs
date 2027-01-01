using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>
/// The tools below the image, the color that they draw with, and the way back. The Tab key stops once for all of them, and the arrow keys
/// lead from one to the next.
/// </summary>
internal sealed partial class ToolPalette : Compound
{
    private readonly StackPanel _row = Row(2);
    private readonly Dictionary<string, ToggleButton> _tools = [];
    private readonly Border _dot = new() { Style = Look("ColorDotStyle") };
    private readonly ToggleButton _color;
    private readonly Button _undo;
    private readonly Button _redo;
    private int? _shown;

    public ToolPalette()
    {
        foreach (var tool in MarkTools.All) _tools[tool] = Add(MarkPictures.Of(MarkIcons.Tool(tool)), new(EditorAction.Tool, Tool: tool));
        _row.Children.Add(new Border { Style = Look("DividerStyle") });
        _color = Add(_dot, new(EditorAction.PickColor));
        _undo = Step("\uE7A7", EditorAction.Undo);
        _redo = Step("\uE7A6", EditorAction.Redo);
        _row.TabFocusNavigation = KeyboardNavigationMode.Once;
        _row.XYFocusKeyboardNavigation = XYFocusKeyboardNavigationMode.Enabled;
        Content = new Border { Style = Look("FloatingStyle"), Padding = new Thickness(4), Child = _row };
        HorizontalAlignment = HorizontalAlignment.Center;
    }

    public event Action<EditorCommand>? Wanted;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        AutomationProperties.SetName(this, T("editor.tools"));
        foreach (var (tool, button) in _tools) Tips.Set(button, T(MarkTools.Title(tool)), MarkTools.Digit(tool)?.ToString());
        Tips.Set(_color, T("marks.pickColor"), EditorAction.PickColor);
        Tips.Set(_undo, T("action.undo"), EditorAction.Undo);
        Tips.Set(_redo, T("studio.menu.redo"), EditorAction.Redo);
    }

    public void Show(EditorState state, bool isPicking)
    {
        foreach (var (tool, button) in _tools) button.IsChecked = state.Tool == tool;
        (_color.IsChecked, _color.IsEnabled) = (isPicking, state.Color is not null);
        (_undo.IsEnabled, _redo.IsEnabled) = (state.CanUndo, state.CanRedo);
        if (state.Color == _shown) return;
        _shown = state.Color;
        _dot.Background = state.Color is { } color ? new SolidColorBrush(MarkColors.Of(color)) : null;
    }

    public void TakeKeyboard()
    {
        var chosen = _tools.Values.FirstOrDefault(button => button.IsChecked == true);
        (chosen ?? _tools.Values.First()).Focus(FocusState.Keyboard);
    }

    private ToggleButton Add(FrameworkElement picture, EditorCommand command)
    {
        var button = new ToggleButton { Style = Look("ToolStyle"), Content = picture };
        button.Click += (_, _) => Wanted?.Invoke(command);
        _row.Children.Add(button);
        return button;
    }

    private Button Step(string glyph, EditorAction action)
    {
        var button = SignButton(glyph, "", () => Wanted?.Invoke(new(action)));
        button.Content = Sign(glyph, "ToolSignStyle");
        button.AllowFocusOnInteraction = false;
        _row.Children.Add(button);
        return button;
    }
}
