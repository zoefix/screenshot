using System.Text.Json;
using Screenshot.Studio.History;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Editor;

/// <summary>Something that the window asks of the engine (windows/editor/src/state.rs). Places are lengths of the window.</summary>
public sealed class EditorRequest
{
    private readonly (string Name, object? Value)[] _fields;

    private EditorRequest(string call, params (string Name, object? Value)[] fields) => (Call, _fields) = (call, fields);

    /// <summary>Only to know how everything is. Tries once more to keep what could not be kept.</summary>
    public static EditorRequest State { get; } = new("state") { KeepsTyping = true };

    public static EditorRequest Release { get; } = new("release");

    public static EditorRequest Undo { get; } = new("undo");

    public static EditorRequest Redo { get; } = new("redo");

    public static EditorRequest Delete { get; } = new("delete");

    public static EditorRequest Duplicate { get; } = new("duplicate");

    /// <summary>Whatever is selected is not any more, or the tool is put away.</summary>
    public static EditorRequest Deselect { get; } = new("deselect");

    /// <summary>Puts a mark down without a mouse, or opens the text that is selected.</summary>
    public static EditorRequest Place { get; } = new("place");

    public static EditorRequest Rotate { get; } = new("rotate");

    public static EditorRequest Flip { get; } = new("flip");

    public static EditorRequest BeginCrop { get; } = new("begin-crop");

    public static EditorRequest ResetCrop { get; } = new("reset-crop");

    public string Call { get; }

    /// <summary>Somebody may go on typing after that.</summary>
    public bool KeepsTyping { get; private init; }

    /// <summary>The tools may look different afterwards, which the settings remember.</summary>
    public bool ChangesStyles { get; private init; }

    /// <summary>How the finished image is going to look.</summary>
    /// <param name="settings">Those that matter for that, with their values.</param>
    public static EditorRequest Look(
        IReadOnlyDictionary<string, object?> settings, OutputStyle style, string backdrops, string? wallpaper) =>
        new("look", ("settings", settings), ("style", Choices.Styles.Of(style)), ("backdrops", backdrops), ("wallpaper", wallpaper))
        {
            KeepsTyping = true,
        };

    /// <param name="color"><c>0xRRGGBB</c></param>
    public static EditorRequest Accent(int color) => new("accent", ("color", color)) { KeepsTyping = true };

    /// <param name="zoom">Null for all of the image.</param>
    public static EditorRequest View(double? zoom, double x, double y) =>
        new("view", ("zoom", zoom), ("x", x), ("y", y)) { KeepsTyping = true };

    /// <summary>What lies at a place stays there.</summary>
    /// <param name="isSettled">There is not more of the same to follow.</param>
    public static EditorRequest Zoom(double zoom, double x, double y, bool isSettled) =>
        new("zoom", ("zoom", zoom), ("x", x), ("y", y), ("isSettled", isSettled)) { KeepsTyping = true };

    public static EditorRequest Press(double x, double y, int clicks) => new("press", ("x", x), ("y", y), ("clicks", clicks));

    public static EditorRequest Drag(double x, double y, bool keepsShape, bool isCentered) =>
        new("drag", ("x", x), ("y", y), ("keepsShape", keepsShape), ("isCentered", isCentered));

    /// <summary>What the pointer looks like there.</summary>
    public static EditorRequest Point(double x, double y) => new("point", ("x", x), ("y", y)) { KeepsTyping = true };

    /// <summary>The same tool once more puts it away.</summary>
    public static EditorRequest Tool(string tool) => new("tool", ("tool", tool));

    public static EditorRequest Choose(string option, string choice) =>
        new("choose", ("option", option), ("choice", choice)) { KeepsTyping = true, ChangesStyles = true };

    /// <summary>Takes the color of the image at a place.</summary>
    public static EditorRequest Pick(double x, double y) =>
        new("pick", ("x", x), ("y", y)) { KeepsTyping = true, ChangesStyles = true };

    /// <summary>Covers places that somebody else has found, in the way the user covers things, and all of them in one step.</summary>
    /// <param name="places">In pixels of the finished image, without its look.</param>
    public static EditorRequest Cover(IReadOnlyList<Box> places) => new("cover", ("places", places));

    /// <summary>In pixels of the image.</summary>
    public static EditorRequest Move(double dx, double dy) => new("move", ("dx", dx), ("dy", dy));

    public static EditorRequest Resize(double dx, double dy) => new("resize", ("dx", dx), ("dy", dy)) { ChangesStyles = true };

    /// <summary>To the next mark, or to the one before.</summary>
    public static EditorRequest Walk(bool isForward) => new("walk", ("isForward", isForward));

    /// <summary>The letters so far.</summary>
    public static EditorRequest Type(string text) => new("type", ("text", text)) { KeepsTyping = true };

    public static EditorRequest EndTyping(string text) => new("end-typing", ("text", text)) { KeepsTyping = true };

    /// <param name="ratio">One of <see cref="CropRatios.All"/>.</param>
    public static EditorRequest Ratio(string ratio) => new("ratio", ("ratio", ratio));

    public static EditorRequest EndCrop(bool applies) => new("end-crop", ("applies", applies));

    internal void Write(Utf8JsonWriter writer)
    {
        writer.WriteStartObject();
        writer.WriteString("call", Call);
        foreach (var (name, value) in _fields)
        {
            writer.WritePropertyName(name);
            Write(writer, value);
        }
        writer.WriteEndObject();
    }

    private static void Write(Utf8JsonWriter writer, object? value)
    {
        switch (value)
        {
            case null: writer.WriteNullValue(); break;
            case bool flag: writer.WriteBooleanValue(flag); break;
            case int number: writer.WriteNumberValue(number); break;
            // There is no other way to write these down.
            case double number: writer.WriteNumberValue(double.IsFinite(number) ? number : 0); break;
            case string text: writer.WriteStringValue(text); break;
            case IReadOnlyDictionary<string, object?> values:
                writer.WriteStartObject();
                foreach (var (name, one) in values)
                {
                    writer.WritePropertyName(name);
                    Write(writer, one);
                }
                writer.WriteEndObject();
                break;
            case IReadOnlyList<Box> places:
                writer.WriteStartArray();
                foreach (var place in places) Write(writer, place);
                writer.WriteEndArray();
                break;
            default: throw new ArgumentOutOfRangeException(nameof(value), value, "nobody asks for that");
        }
    }

    private static void Write(Utf8JsonWriter writer, Box place)
    {
        writer.WriteStartObject();
        writer.WriteNumber("x", place.Left);
        writer.WriteNumber("y", place.Top);
        writer.WriteNumber("width", place.Width);
        writer.WriteNumber("height", place.Height);
        writer.WriteEndObject();
    }
}
