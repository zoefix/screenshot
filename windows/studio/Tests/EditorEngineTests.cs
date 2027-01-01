using Screenshot.Studio.Bridging;
using Screenshot.Studio.Editor;
using Screenshot.Studio.History;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>Through the library that the window uses, with a capture in files. Only the window itself is missing.</summary>
public sealed class EditorEngineTests : IDisposable
{
    private const int Width = 400;
    private const int Height = 200;

    private readonly string _root = Directory.CreateTempSubdirectory("screenshot-editor-").FullName;
    private readonly Bench _bench = new();

    public EditorEngineTests()
    {
        var folder = Directory.CreateDirectory(Path.Combine(_root, Entries.Id(1))).FullName;
        File.WriteAllText(Path.Combine(folder, "entry.json"), $$"""
            {"id":"{{Entries.Id(1)}}","date":"2026-12-31T15:26:00.000Z","kind":"selection","appName":"Excel","width":{{Width}},
            "height":{{Height}},"scale":2,"style":"plain"}
            """);
        var pixels = new byte[Width * Height * 4];
        Array.Fill<byte>(pixels, 255);
        File.WriteAllBytes(Path.Combine(folder, "image.png"), Png.Encode(pixels, Width, Height));
    }

    private string Marks => Path.Combine(_root, Entries.Id(1), "marks.json");

    public void Dispose() => Directory.Delete(_root, recursive: true);

    private EditorEngine Open()
    {
        RequireWindows();
        return EditorEngine.Open(_root, Entries.Id(1), _bench.Preferences.Get(Key.EditorMarkStyles))!;
    }

    /// <summary>The engine paints with Direct3D, which no other system has.</summary>
    private static void RequireWindows() => Assert.SkipUnless(OperatingSystem.IsWindows(), "there is no editor on this system");

    private EditorModel ModelOf(EditorEngine engine) =>
        new(engine, _bench.Preferences, new ToStudio.About("1", "", _root, null, _root), OutputStyle.Plain, 0x0078D4);

    [Fact]
    public void What_is_not_there_does_not_open()
    {
        RequireWindows();
        Assert.Null(EditorEngine.Open(_root, Entries.Id(9), ""));
        Assert.Null(EditorEngine.Open("History", Entries.Id(1), ""));
        Assert.Null(EditorEngine.Open(_root, "..", ""));
    }

    [Fact]
    public void What_is_drawn_is_there_when_the_window_closes()
    {
        using (var engine = Open())
        {
            var model = ModelOf(engine);
            Assert.Equal((Width, Height, false), (model.State.Width, model.State.Height, model.State.CanUndo));
            Assert.True(model.Perform(new EditorCommand(EditorAction.Tool, Tool: "rectangle")));
            Assert.True(model.Perform(new EditorCommand(EditorAction.Place)));
            Assert.Equal((true, true, "rectangle"), (model.State.CanUndo, model.State.HasSelection, model.State.StyledTool));
            model.Ask(EditorRequest.Choose("color", "blue"));
            Assert.Equal(0x0A84FF, model.State.Color);
            Assert.NotEqual("", _bench.Preferences.Get(Key.EditorMarkStyles));
            Assert.True(engine.Finish());
            Assert.True(File.Exists(Marks));
            Assert.True(new CaptureStore(_root).Entry(Entries.Id(1))!.HasMarks);
            Assert.True(model.Perform(new EditorCommand(EditorAction.Rotate)));
        }
        using var again = Open();
        // The same color as the last time, and turned.
        var later = ModelOf(again);
        Assert.Equal((Height, Width), (later.State.Width, later.State.Height));
        later.Ask(EditorRequest.Tool("rectangle"));
        Assert.Equal(0x0A84FF, later.State.Color);
    }

    [Fact]
    public void Every_tool_and_everything_about_it_can_be_shown()
    {
        using var engine = Open();
        var model = ModelOf(engine);
        foreach (var tool in MarkTools.All)
        {
            model.Ask(EditorRequest.Tool(tool));
            Assert.Equal(tool, model.State.Tool);
            Assert.NotEmpty(model.State.Options);
            foreach (var choice in model.State.Options.SelectMany(option => option.Choices))
            {
                Assert.True(choice.Name is not null || choice.Text is not null, $"{tool}: {choice.Id}");
                if (choice.Symbol is { } symbol) Assert.NotEmpty(MarkIcons.Symbol(symbol));
                else Assert.True(choice.Color is not null || choice.Dot is not null || choice.Text is not null, $"{tool}: {choice.Id}");
            }
        }
    }

    [Fact]
    public void The_key_finds_every_mark_and_then_the_way_out()
    {
        using var engine = Open();
        var model = ModelOf(engine);
        foreach (var tool in new[] { "rectangle", "ellipse" })
        {
            model.Ask(EditorRequest.Tool(tool));
            model.Ask(EditorRequest.Place);
        }
        model.Ask(EditorRequest.Deselect);
        Assert.True(model.Perform(new EditorCommand(EditorAction.WalkOn)));
        Assert.Equal("rectangle", model.State.StyledTool);
        Assert.True(model.Perform(new EditorCommand(EditorAction.WalkOn)));
        Assert.False(model.Perform(new EditorCommand(EditorAction.WalkOn)));
    }

    [Fact]
    public void What_was_found_is_covered_in_one_step()
    {
        using var engine = Open();
        var model = ModelOf(engine);
        var version = model.State.Version;
        model.Ask(EditorRequest.Cover([new Box(20, 20, 60, 24), new Box(20, 80, 60, 24)]));
        Assert.Equal(2, model.State.Covered);
        Assert.Equal(version + 1, model.State.Version);
        model.Ask(EditorRequest.Undo);
        Assert.Null(model.State.Covered);
        Assert.False(model.State.CanUndo);
        // Its look is nothing that is in the image.
        version = model.State.Version;
        model.Choose(OutputStyle.Backdrop);
        Assert.Equal(version, model.State.Version);
    }

    [Fact]
    public void Letters_take_room_while_they_are_typed()
    {
        using var engine = Open();
        var model = ModelOf(engine);
        model.Ask(EditorRequest.Tool("text"));
        model.Ask(EditorRequest.Place);
        Assert.True(model.IsTyping);
        var before = model.State.Typing!;
        model.Type("Hello\rWorld");
        var after = model.State.Typing!;
        Assert.True(after.Place.Width > before.Place.Width && after.Place.Height > before.Place.Height);
        Assert.Equal("Hello\nWorld", after.Text);
        model.Ask(EditorRequest.Choose("size", "40"));
        Assert.True(model.State.Typing!.Place.Width > after.Place.Width);
        model.EndTyping();
        Assert.Equal((false, true), (model.IsTyping, model.State.HasSelection));
    }

    [Fact]
    public async Task Belongs_to_one_thread_and_any_may_wait()
    {
        var engine = Open();
        // Whoever asks first owns it.
        var owner = new Thread(() => ModelOf(engine));
        owner.Start();
        owner.Join();
        Assert.Equal("refused", Assert.Throws<BridgeException>(() => engine.Ask(EditorRequest.State)).Problem);
        Assert.True(await Task.Run(engine.Finish, TestContext.Current.CancellationToken));
        engine.Dispose();
        engine.Dispose();
        Assert.Throws<ObjectDisposedException>(() => engine.Ask(EditorRequest.State));
    }

    [Fact]
    public void Nothing_that_makes_no_sense_gets_through()
    {
        using var engine = Open();
        Assert.False(engine.Attach(0, 100, 100, 1));
        Assert.False(engine.Resize(0, 100, 1));
        Assert.False(engine.Resize(100, 100, double.NaN));
    }
}
