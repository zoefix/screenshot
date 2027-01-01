using System.Text.Json;
using System.Text.RegularExpressions;
using Screenshot.Studio.Editor;
using Screenshot.Studio.History;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>What both sides have agreed on, as the sources of the engine have it.</summary>
public sealed partial class EditorRequestTests
{
    private static readonly EditorRequest[] s_all =
    [
        EditorRequest.State, EditorRequest.Look(new Dictionary<string, object?>(), OutputStyle.Plain, "", null), EditorRequest.Accent(1),
        EditorRequest.View(null, 0, 0), EditorRequest.Zoom(1, 0, 0, true), EditorRequest.Press(0, 0, 1),
        EditorRequest.Drag(0, 0, true, false), EditorRequest.Release, EditorRequest.Point(0, 0), EditorRequest.Tool("pen"),
        EditorRequest.Choose("", ""), EditorRequest.Pick(0, 0), EditorRequest.Cover([]),
        EditorRequest.Undo, EditorRequest.Redo, EditorRequest.Delete, EditorRequest.Duplicate, EditorRequest.Deselect,
        EditorRequest.Move(1, 1), EditorRequest.Resize(1, 1), EditorRequest.Walk(true), EditorRequest.Place, EditorRequest.Type(""),
        EditorRequest.EndTyping(""), EditorRequest.Rotate, EditorRequest.Flip, EditorRequest.BeginCrop, EditorRequest.Ratio("free"),
        EditorRequest.ResetCrop, EditorRequest.EndCrop(true),
    ];

    [Fact]
    public void The_engine_knows_all_of_them()
    {
        var known = Members("windows/editor/src/state.rs", "Request");
        Assert.All(s_all, request =>
        {
            Assert.True(known.TryGetValue(request.Call, out var fields), request.Call);
            var json = FakeEngine.Json(request);
            Assert.Equal(request.Call, json.GetProperty("call").GetString());
            Check.Same(fields!, json.EnumerateObject().Select(one => one.Name).Where(name => name != "call").Order(StringComparer.Ordinal));
        });
    }

    [Fact]
    public void The_engine_knows_all_proportions()
    {
        var known = Members("windows/editor/src/crop.rs", "Ratio").Keys;
        Check.Same(known.Order(StringComparer.Ordinal), CropRatios.All.Order(StringComparer.Ordinal));
    }

    [Fact]
    public void Places_are_written_like_all_others()
    {
        var places = FakeEngine.Json(EditorRequest.Cover([new Box(1, 2, 3, 4), new Box(5, 6, 7, 8.5)])).GetProperty("places");
        Assert.Equal(2, places.GetArrayLength());
        Assert.Equal("{\"x\":5,\"y\":6,\"width\":7,\"height\":8.5}", places[1].GetRawText());
    }

    [Fact]
    public void Numbers_that_nobody_can_write_down_do_no_harm()
    {
        var json = FakeEngine.Json(EditorRequest.Press(double.NaN, double.PositiveInfinity, 1));
        Assert.Equal((0.0, 0.0), (json.GetProperty("x").GetDouble(), json.GetProperty("y").GetDouble()));
    }

    /// <summary>What is in an enumeration in Rust, with the fields of each, as JSON has their names.</summary>
    private static Dictionary<string, List<string>> Members(string file, string name)
    {
        var source = Repository.Read(file);
        var start = source.IndexOf($"pub enum {name} {{", StringComparison.Ordinal);
        Assert.True(start >= 0, file);
        var body = source[start..source.IndexOf("\n}", start, StringComparison.Ordinal)];
        return Member().Matches(body).ToDictionary(
            member => Inside().Replace(member.Groups[1].Value, "-$1").ToLowerInvariant(),
            member => Field().Matches(member.Value).Select(field => Camel(field.Groups[1].Value)).Order(StringComparer.Ordinal).ToList());
    }

    private static string Camel(string name) => Underscore().Replace(name, match => match.Groups[1].Value.ToUpperInvariant());

    [GeneratedRegex(@"^    ([A-Z]\w+)(?: \{.*?^    \})?,", RegexOptions.Multiline | RegexOptions.Singleline)]
    private static partial Regex Member();

    [GeneratedRegex(@"^        (\w+): ", RegexOptions.Multiline)]
    private static partial Regex Field();

    [GeneratedRegex("(?<!^)([A-Z])")]
    private static partial Regex Inside();

    [GeneratedRegex("_([a-z])")]
    private static partial Regex Underscore();
}

public sealed class EditorStateTests
{
    [Fact]
    public void Reads_what_the_engine_says()
    {
        using var json = JsonDocument.Parse("""
            {"tool":"text","styledTool":"text","color":16729402,"options":[
            {"id":"width","choices":[{"id":"2","name":"amount.width","amount":"1","symbol":null,"dot":5.0,"color":null,"text":null,
            "isChosen":true}]}],"hasSelection":true,"selection":3,"canUndo":true,"canRedo":false,"crop":null,"width":900,"height":560,
            "zoom":0.5,"isFitted":true,"extent":[800,600],"offset":[1.5,2],"content":{"x":10,"y":20,"width":300,"height":200},
            "typing":{"id":3,"text":"Hi","place":{"x":1,"y":2,"width":3,"height":4},"size":20,"color":255,"alignment":"center"},
            "pointer":"resize-down","version":7,"covered":2,"isUnsaved":false}
            """);
        var state = EditorState.Read(json.RootElement);
        Assert.Equal(("text", "text"), (state.Tool, state.StyledTool));
        Assert.Equal(0xFF453A, state.Color);
        Assert.Equal(3, state.Selection);
        Assert.Equal((true, true, false, true, false), (state.HasSelection, state.CanUndo, state.CanRedo, state.IsFitted, state.IsUnsaved));
        Assert.Equal((900, 560, 0.5), (state.Width, state.Height, state.Zoom));
        Assert.Equal(((800.0, 600.0), (1.5, 2.0)), (state.Extent, state.Offset));
        Assert.Equal(new EditorSpot(10, 20, 300, 200), state.Content);
        Assert.Equal(new EditorTyping(3, "Hi", new EditorSpot(1, 2, 3, 4), 20, 255, "center"), state.Typing);
        Assert.Equal("resize-down", state.Pointer);
        Assert.Equal(7, state.Version);
        Assert.Equal(2, state.Covered);
        Assert.Null(state.Crop);
        var choice = Assert.Single(Assert.Single(state.Options).Choices);
        Assert.Equal(new EditorChoice("2", "amount.width", "1", null, 5, null, null, true), choice);
    }

    [Fact]
    public void Reads_what_would_be_left()
    {
        using var json = JsonDocument.Parse("""
            {"tool":null,"styledTool":null,"color":null,"options":[],"hasSelection":false,"canUndo":false,"canRedo":false,
            "crop":{"ratio":"square","width":560,"height":560},"width":900,"height":560,"zoom":1,"isFitted":true,"extent":[1,1],
            "offset":[0,0],"content":{"x":0,"y":0,"width":1,"height":1},"typing":null,"pointer":null,"version":0,"covered":null,
            "isUnsaved":true}
            """);
        var state = EditorState.Read(json.RootElement);
        Assert.Equal(new EditorCrop("square", 560, 560), state.Crop);
        Assert.Null(state.Tool ?? state.StyledTool ?? state.Pointer);
        Assert.Null(state.Color);
        Assert.Null(state.Covered);
        // An engine that is older than this does not tell.
        Assert.Null(state.Selection);
        Assert.True(state.IsUnsaved);
    }
}

public sealed class EditorKeysTests
{
    private const ushort Tab = 0x09;
    private const ushort Enter = 0x0D;
    private const ushort Escape = 0x1B;
    private const ushort Space = 0x20;
    private const ushort Up = 0x26;
    private const ushort Delete = 0x2E;
    private const ushort Plus = 0xBB;

    private static EditorAction? Find(ushort key, Modifiers held, KeyboardPlace place) => EditorKeys.Find(key, held, place)?.Action;

    [Fact]
    public void Most_keys_work_above_the_tools_as_well()
    {
        (ushort Key, Modifiers Held, EditorAction Action)[] all =
        [
            ('Z', Modifiers.Control, EditorAction.Undo), ('Y', Modifiers.Control, EditorAction.Redo),
            ('Z', Modifiers.Control | Modifiers.Shift, EditorAction.Redo), ('D', Modifiers.Control, EditorAction.Duplicate),
            ('C', Modifiers.Control, EditorAction.Copy), ('S', Modifiers.Control, EditorAction.Save),
            ('0', Modifiers.Control, EditorAction.Fit), ('1', Modifiers.Control, EditorAction.Actual),
            (Plus, Modifiers.Control, EditorAction.ZoomIn), (Plus, Modifiers.Control | Modifiers.Shift, EditorAction.ZoomIn),
            ('I', Modifiers.None, EditorAction.PickColor), ('O', Modifiers.None, EditorAction.Read),
            ('T', Modifiers.None, EditorAction.Translate),
            ('P', Modifiers.None, EditorAction.Pin), (Delete, Modifiers.None, EditorAction.Delete),
            (Escape, Modifiers.None, EditorAction.Leave), ('5', Modifiers.None, EditorAction.Tool),
        ];
        foreach (var (key, held, action) in all)
        {
            Assert.Equal(action, Find(key, held, KeyboardPlace.Canvas));
            Assert.Equal(action, Find(key, held, KeyboardPlace.Tools));
        }
    }

    [Fact]
    public void Arrows_move_by_one_pixel_or_by_ten()
    {
        EditorCommand? Pressed(Modifiers held) => EditorKeys.Find(Up, held, KeyboardPlace.Canvas);
        Assert.Equal(new EditorCommand(EditorAction.Move, Dy: -1), Pressed(Modifiers.None));
        Assert.Equal(new EditorCommand(EditorAction.Move, Dy: -10), Pressed(Modifiers.Shift));
        Assert.Equal(new EditorCommand(EditorAction.Resize, Dy: -1), Pressed(Modifiers.Control));
        Assert.Equal(new EditorCommand(EditorAction.Resize, Dy: -10), Pressed(Modifiers.Control | Modifiers.Shift));
        Assert.Null(Pressed(Modifiers.Alt));
    }

    [Fact]
    public void Buttons_keep_the_keys_that_press_them()
    {
        foreach (var key in new[] { Space, Enter, Tab, Up })
        {
            Assert.NotNull(EditorKeys.Find(key, Modifiers.None, KeyboardPlace.Canvas));
            Assert.Null(EditorKeys.Find(key, Modifiers.None, KeyboardPlace.Tools));
        }
    }

    [Fact]
    public void Lists_and_texts_keep_the_letters()
    {
        // In a list this leads to the first choice that begins with it.
        Assert.Null(Find('P', Modifiers.None, KeyboardPlace.Look));
        Assert.Equal(EditorAction.Undo, Find('Z', Modifiers.Control, KeyboardPlace.Look));
        Assert.Null(Find('Z', Modifiers.Control, KeyboardPlace.Text));
        Assert.Null(Find('C', Modifiers.Control, KeyboardPlace.Text));
        Assert.Null(Find(Escape, Modifiers.None, KeyboardPlace.Text));
        Assert.Equal(EditorAction.Save, Find('S', Modifiers.Control, KeyboardPlace.Text));
        Assert.Equal(EditorAction.ZoomIn, Find(Plus, Modifiers.Control, KeyboardPlace.Text));
    }

    [Fact]
    public void Whoever_holds_a_key_down_does_not_choose_a_tool_again_and_again()
    {
        Assert.True(EditorKeys.Repeats(EditorAction.Move));
        Assert.True(EditorKeys.Repeats(EditorAction.Undo));
        Assert.False(EditorKeys.Repeats(EditorAction.Tool));
        Assert.False(EditorKeys.Repeats(EditorAction.Copy));
    }
}

public sealed class MarkToolsTests
{
    [Fact]
    public void The_digits_choose_them_in_their_order()
    {
        foreach (var (tool, digit) in MarkTools.All.Zip("1234567890"))
        {
            Assert.Equal(digit, MarkTools.Digit(tool));
            Assert.Equal(tool, MarkTools.For(digit));
        }
        Assert.Null(MarkTools.Digit("stamp"));
        Assert.Null(MarkTools.Digit("hammer"));
        Assert.Null(MarkTools.For('x'));
    }

    [Fact]
    public void Every_tool_has_a_picture_that_fits_into_its_square()
    {
        string[] symbols =
        [
            "arrow", "bent", "line", "hollow", "tinted", "solid", "letter", "label", "leading", "center", "trailing", "pixels", "blur",
            "bar", "flip", "secrets",
        ];
        foreach (var parts in MarkTools.All.Select(MarkIcons.Tool).Concat(symbols.Select(MarkIcons.Symbol)))
        {
            Assert.NotEmpty(parts);
            Assert.All(parts, part => Assert.True(part.Letters is null ? part.Shapes.Count > 0 : part.LetterSize > 0));
            var corners = parts.SelectMany(part => part.Shapes).SelectMany(shape => shape);
            Assert.All(corners, corner =>
            {
                Assert.InRange(corner.X, 0, MarkIcons.Side);
                Assert.InRange(corner.Y, 0, MarkIcons.Side);
            });
        }
        Assert.Empty(MarkIcons.Tool("hammer"));
    }

    [Fact]
    public void A_frame_has_a_hole()
    {
        // Lines that run the other way round leave out what they are around.
        var shapes = Assert.Single(MarkIcons.Tool("ellipse")).Shapes;
        Assert.Equal(2, shapes.Count);
        Assert.True(Area(shapes[0]) * Area(shapes[1]) < 0);

        static double Area((double X, double Y)[] shape) => Enumerable.Range(0, shape.Length).Sum(index =>
        {
            var (one, next) = (shape[index], shape[(index + 1) % shape.Length]);
            return one.X * next.Y - next.X * one.Y;
        });
    }

    [Fact]
    public void Proportions_are_numbers_or_texts()
    {
        Assert.Equal("16:9", CropRatios.Label("wide", key => $"<{key}>"));
        Assert.Equal("<editor.crop.free>", CropRatios.Label("free", key => $"<{key}>"));
    }
}

public sealed class GestureTests
{
    [Fact]
    public void Clicks_belong_together_when_they_are_near()
    {
        var clicks = new ClickCounter(TimeSpan.FromMilliseconds(500));
        int Press(double x, int milliseconds) => clicks.Press(x, 0, TimeSpan.FromMilliseconds(milliseconds));
        Assert.Equal((1, 2, 3), (Press(10, 0), Press(11, 300), Press(12, 600)));
        Assert.Equal(1, Press(12, 1200));
        Assert.Equal(1, Press(40, 1300));
    }

    [Fact]
    public void Two_fingers_pull_the_image_apart()
    {
        var pinch = new Pinch();
        pinch.Press(1, 0, 0);
        Assert.Null(pinch.Move(1, 10, 0));
        Assert.False(pinch.IsActive);
        pinch.Press(2, 110, 0);
        Assert.True(pinch.IsActive);
        Assert.Equal((2.0, 110.0, 0.0, 50.0, 0.0), pinch.Move(2, 210, 0));
        Assert.Null(pinch.Move(3, 0, 0));
        pinch.Release(1);
        Assert.Equal((false, false), (pinch.IsActive, pinch.IsEmpty));
        pinch.Release(2);
        Assert.True(pinch.IsEmpty);
    }

    [Fact]
    public void Something_that_glides_arrives()
    {
        var glide = new Glide();
        glide.Begin((0, 0), (0, 100));
        var (last, steps) = (0.0, 0);
        while (glide.IsMoving)
        {
            var (x, y) = glide.Step(TimeSpan.FromMilliseconds(16));
            Assert.Equal(0, x);
            Assert.True(y > last);
            (last, steps) = (y, steps + 1);
        }
        Assert.Equal(100, last);
        Assert.InRange(steps, 5, 40);
        glide.Begin((5, 5), (5, 5.2));
        Assert.False(glide.IsMoving);
    }

    [Fact]
    public void The_wheel_goes_as_far_as_the_keys()
    {
        Assert.Equal(1.25, EditorZoom.Factor(120), 6);
        Assert.Equal(1 / 1.25, EditorZoom.Factor(-120), 6);
        Assert.Equal((0.05, 8.0), (EditorZoom.Clamped(0), EditorZoom.Clamped(100)));
        Assert.Equal("67%", EditorZoom.Percent(0.666));
    }

    [Theory]
    [InlineData("leading", 100, 90)]
    [InlineData("center", 60, 130)]
    [InlineData("trailing", 60, 90)]
    public void A_text_has_room_where_it_grows(string alignment, double left, double width)
    {
        var box = TypingBox.Of(new EditorTyping(1, "", new EditorSpot(100, 50, 50, 30), 20, 0, alignment));
        Assert.Equal(new TypingBox(left, 50, width, 70), box);
    }
}
