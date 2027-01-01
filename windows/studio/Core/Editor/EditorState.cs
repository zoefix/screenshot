using System.Text.Json;

namespace Screenshot.Studio.Editor;

/// <summary>A place in the window, from the top left corner of the canvas.</summary>
public readonly record struct EditorSpot(double X, double Y, double Width, double Height);

/// <summary>How everything in the editor is now (windows/editor/src/state.rs). Lengths are those of the window.</summary>
public sealed record EditorState
{
    /// <summary>The tool that is chosen, one of <see cref="MarkTools.All"/>.</summary>
    public string? Tool { get; init; }

    /// <summary>The one whose options are on offer, which is that of a mark when one is selected.</summary>
    public string? StyledTool { get; init; }

    /// <summary><c>0xRRGGBB</c></summary>
    public int? Color { get; init; }

    public IReadOnlyList<EditorOption> Options { get; init; } = [];

    public bool HasSelection { get; init; }

    /// <summary>The number of the mark that is selected.</summary>
    public long? Selection { get; init; }

    public bool CanUndo { get; init; }

    public bool CanRedo { get; init; }

    /// <summary>Null while nobody is cropping.</summary>
    public EditorCrop? Crop { get; init; }

    /// <summary>Of what is left of the image, in its pixels, like the height.</summary>
    public int Width { get; init; }

    public int Height { get; init; }

    public double Zoom { get; init; }

    /// <summary>All of the image shows, whatever the size of the window.</summary>
    public bool IsFitted { get; init; }

    /// <summary>How much there is to scroll, and where it is now.</summary>
    public (double Width, double Height) Extent { get; init; }

    public (double X, double Y) Offset { get; init; }

    /// <summary>The image without what lies around it.</summary>
    public EditorSpot Content { get; init; }

    /// <summary>Null while nobody is typing.</summary>
    public EditorTyping? Typing { get; init; }

    /// <summary>What the pointer looks like, if somebody has asked for that.</summary>
    public string? Pointer { get; init; }

    /// <summary>
    /// Goes up whenever something else is in the image: with every change of the marks, and when it is turned or cropped. Its look does not
    /// count.
    /// </summary>
    public long Version { get; init; }

    /// <summary>How many places were covered, if somebody has just asked for that.</summary>
    public int? Covered { get; init; }

    /// <summary>What was done last has not been kept.</summary>
    public bool IsUnsaved { get; init; }

    /// <exception cref="KeyNotFoundException">Something is missing that has to be there.</exception>
    public static EditorState Read(JsonElement state) => new()
    {
        Tool = Text(state, "tool"), StyledTool = Text(state, "styledTool"), Color = Number(state, "color"),
        Options = [.. state.GetProperty("options").EnumerateArray().Select(EditorOption.Read)],
        HasSelection = state.GetProperty("hasSelection").GetBoolean(),
        Selection = state.TryGetProperty("selection", out var mark) && mark.ValueKind == JsonValueKind.Number ? mark.GetInt64() : null,
        CanUndo = state.GetProperty("canUndo").GetBoolean(), CanRedo = state.GetProperty("canRedo").GetBoolean(),
        Crop = Part(state, "crop") is { } crop ? EditorCrop.Read(crop) : null,
        Width = state.GetProperty("width").GetInt32(), Height = state.GetProperty("height").GetInt32(),
        Zoom = state.GetProperty("zoom").GetDouble(), IsFitted = state.GetProperty("isFitted").GetBoolean(),
        Extent = Pair(state.GetProperty("extent")), Offset = Pair(state.GetProperty("offset")),
        Content = Spot(state.GetProperty("content")),
        Typing = Part(state, "typing") is { } typing ? EditorTyping.Read(typing) : null,
        Pointer = Text(state, "pointer"), Version = state.GetProperty("version").GetInt64(), Covered = Number(state, "covered"),
        IsUnsaved = state.GetProperty("isUnsaved").GetBoolean(),
    };

    internal static string? Text(JsonElement state, string name) =>
        state.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;

    internal static int? Number(JsonElement state, string name) =>
        state.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Number ? value.GetInt32() : null;

    private static JsonElement? Part(JsonElement state, string name) =>
        state.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Object ? value : null;

    private static (double, double) Pair(JsonElement pair) => (pair[0].GetDouble(), pair[1].GetDouble());

    internal static EditorSpot Spot(JsonElement spot) => new(
        spot.GetProperty("x").GetDouble(), spot.GetProperty("y").GetDouble(), spot.GetProperty("width").GetDouble(),
        spot.GetProperty("height").GetDouble());
}

/// <summary>Something that can be chosen for a tool or a mark, such as how thick it is.</summary>
public sealed record EditorOption(string Id, IReadOnlyList<EditorChoice> Choices)
{
    internal static EditorOption Read(JsonElement option) => new(
        option.GetProperty("id").GetString()!, [.. option.GetProperty("choices").EnumerateArray().Select(EditorChoice.Read)]);
}

/// <summary>One of the choices, as a button shows it: a picture, a dot, a color or a few letters.</summary>
/// <param name="Name">The key of its name. Null for what speaks for itself.</param>
/// <param name="Amount">What goes into the place in that text, if it has one.</param>
/// <param name="Symbol">The name of a picture, which <see cref="MarkIcons"/> draws.</param>
/// <param name="Dot">How wide the dot is, in points.</param>
/// <param name="Color"><c>0xRRGGBB</c></param>
public sealed record EditorChoice(
    string Id, string? Name, string? Amount, string? Symbol, double? Dot, int? Color, string? Text, bool IsChosen)
{
    internal static EditorChoice Read(JsonElement choice) => new(
        choice.GetProperty("id").GetString()!, EditorState.Text(choice, "name"), EditorState.Text(choice, "amount"),
        EditorState.Text(choice, "symbol"),
        choice.TryGetProperty("dot", out var dot) && dot.ValueKind == JsonValueKind.Number ? dot.GetDouble() : null,
        EditorState.Number(choice, "color"), EditorState.Text(choice, "text"), choice.GetProperty("isChosen").GetBoolean());
}

/// <summary>What would be left of the image.</summary>
/// <param name="Ratio">One of <see cref="CropRatios.All"/>.</param>
/// <param name="Width">In pixels of the image, like the height.</param>
public sealed record EditorCrop(string Ratio, int Width, int Height)
{
    internal static EditorCrop Read(JsonElement crop) =>
        new(crop.GetProperty("ratio").GetString()!, crop.GetProperty("width").GetInt32(), crop.GetProperty("height").GetInt32());
}

/// <summary>A text that is being typed: where it goes, and how it is written.</summary>
/// <param name="Id">The number of its mark.</param>
/// <param name="Size">Of the font, in lengths of the window.</param>
/// <param name="Color"><c>0xRRGGBB</c></param>
/// <param name="Alignment"><c>leading</c>, <c>center</c> or <c>trailing</c>.</param>
public sealed record EditorTyping(long Id, string Text, EditorSpot Place, double Size, int Color, string Alignment)
{
    internal static EditorTyping Read(JsonElement typing) => new(
        typing.GetProperty("id").GetInt64(), typing.GetProperty("text").GetString()!, EditorState.Spot(typing.GetProperty("place")),
        typing.GetProperty("size").GetDouble(), typing.GetProperty("color").GetInt32(), typing.GetProperty("alignment").GetString()!);
}
