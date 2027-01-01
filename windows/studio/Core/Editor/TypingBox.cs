namespace Screenshot.Studio.Editor;

/// <summary>
/// Where the field lies in which a text is typed. Its letters are right where the engine is going to paint them, and on the sides to which
/// the text grows there is room for what comes next, so that nothing has to scroll.
/// </summary>
public readonly record struct TypingBox(double Left, double Top, double Width, double Height)
{
    public static TypingBox Of(EditorTyping typing)
    {
        var (x, y, width, height) = typing.Place;
        var room = typing.Size * 2;
        var left = typing.Alignment == "leading" ? 0 : room;
        var right = typing.Alignment == "trailing" ? 0 : room;
        return new TypingBox(x - left, y, width + left + right, height + room);
    }
}
