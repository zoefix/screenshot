using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>
/// The field in which a text is typed. It has no frame and lies exactly where the engine is going to paint the same letters, so nothing
/// jumps when somebody has finished.
/// </summary>
internal sealed partial class EditorCanvas
{
    /// <summary>The engine keeps 20 000 bytes, and none of these takes more than three.</summary>
    private const int MostLetters = 6_000;

    private readonly TextBox _field = new() { Style = Look("TypingStyle"), MaxLength = MostLetters, Visibility = Visibility.Collapsed };

    /// <summary>The mark whose text is in the field.</summary>
    private long? _typed;

    /// <summary>Something in the window has the keyboard now. Whoever goes on elsewhere has finished the text.</summary>
    public void Notice(object place)
    {
        if (_typed is null || Equals(place, _field)) return;
        // A click on the image has ended it already, if it was meant to do so.
        if (Equals(place, this)) _field.Focus(FocusState.Programmatic);
        else _model?.EndTyping();
    }

    /// <summary>As if somebody had typed it.</summary>
    internal void Write(string letters)
    {
        _field.Text = letters;
        _field.SelectionStart = letters.Length;
    }

    private void ListenToField()
    {
        _field.TextChanged += (_, _) =>
        {
            if (_typed is not null) _model?.Type(_field.Text);
        };
        _field.PreviewKeyDown += (_, args) =>
        {
            var held = Input.Held();
            if ((held, args.Key) is not ((Modifiers.None, VirtualKey.Escape) or (Modifiers.Control, VirtualKey.Enter))) return;
            args.Handled = true;
            _model?.EndTyping();
        };
    }

    /// <param name="typing">Null while nobody is typing.</param>
    private void ShowField(EditorTyping? typing)
    {
        if (typing is null)
        {
            if (_typed is null) return;
            _typed = null;
            var hadKeyboard = _field.FocusState != FocusState.Unfocused;
            _field.Visibility = Visibility.Collapsed;
            _field.Text = "";
            // The keys go on with the image.
            if (hadKeyboard) TakeKeyboard();
            return;
        }
        var box = TypingBox.Of(typing);
        _field.Margin = new Thickness(box.Left, box.Top, 0, 0);
        (_field.Width, _field.Height, _field.FontSize) = (box.Width, box.Height, Math.Max(typing.Size, 1));
        _field.Foreground = new SolidColorBrush(MarkColors.Of(typing.Color));
        _field.TextAlignment = typing.Alignment switch
        {
            "center" => TextAlignment.Center,
            "trailing" => TextAlignment.Right,
            _ => TextAlignment.Left,
        };
        if (_typed == typing.Id) return;
        // While the letters of this text come into the field, nobody has typed them.
        _typed = null;
        _field.Text = typing.Text;
        _field.Visibility = Visibility.Visible;
        _field.SelectionStart = _field.Text.Length;
        _typed = typing.Id;
        // Nothing that has no place yet can have the keyboard.
        _field.UpdateLayout();
        _field.Focus(FocusState.Programmatic);
    }
}
