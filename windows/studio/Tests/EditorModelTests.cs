using System.Text;
using System.Text.Json;
using Screenshot.Studio.Editor;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>An engine that paints nothing, and remembers what it was asked for.</summary>
internal sealed class FakeEngine : IEditorEngine
{
    public EditorState State { get; set; } = new() { Zoom = 1, IsFitted = true };

    /// <summary>What a request makes of the state.</summary>
    public Dictionary<string, Func<EditorState, EditorState>> Effects { get; } = [];

    /// <summary>The names of the requests, and the letters that came with them.</summary>
    public List<string> Calls { get; } = [];

    public List<JsonElement> Requests { get; } = [];

    public string Tools { get; set; } = "";

    public bool Writes { get; set; } = true;

    /// <summary>How often somebody has waited until everything was written.</summary>
    public int Waits { get; private set; }

    public static JsonElement Json(EditorRequest request)
    {
        using var stream = new MemoryStream();
        using (var writer = new Utf8JsonWriter(stream)) request.Write(writer);
        return JsonDocument.Parse(Encoding.UTF8.GetString(stream.ToArray())).RootElement;
    }

    public EditorState Ask(EditorRequest request)
    {
        var json = Json(request);
        Requests.Add(json);
        Calls.Add(json.TryGetProperty("text", out var letters) ? $"{request.Call} {letters.GetString()}" : request.Call);
        return State = Effects.TryGetValue(request.Call, out var effect) ? effect(State) : State;
    }

    public string Styles() => Tools;

    public bool Finish()
    {
        Waits++;
        return Writes;
    }

    /// <summary>What was asked for since the last time.</summary>
    public IReadOnlyList<string> Take()
    {
        string[] calls = [.. Calls];
        Calls.Clear();
        return calls;
    }
}

public sealed class EditorModelTests
{
    private static readonly EditorTyping s_typing = new(7, "", new EditorSpot(10, 20, 30, 40), 20, 0xFF453A, "leading");

    private readonly Bench _bench = new();
    private readonly FakeEngine _engine = new();
    private readonly EditorModel _model;
    private int _changes;

    public EditorModelTests()
    {
        _engine.Effects["end-typing"] = state => state with { Typing = null };
        _engine.Effects["type"] = state => state;
        _model = new EditorModel(
            _engine, _bench.Preferences, new ToStudio.About("1", "", @"C:\Backdrops", null, ""), OutputStyle.Transparent, 0x0078D4);
        _model.Changed += () => _changes++;
    }

    /// <summary>From now on somebody is typing.</summary>
    private void BeginTyping(string text = "")
    {
        _engine.Effects["release"] = state => state with { Typing = s_typing with { Text = text }, HasSelection = true };
        _model.Ask(EditorRequest.Release);
        _engine.Take();
    }

    private bool Perform(EditorAction action, string? tool = null) => _model.Perform(new EditorCommand(action, 1, 0, tool));

    [Fact]
    public void Begins_with_everything_that_the_look_is_made_of()
    {
        Check.Same(["accent", "look"], _engine.Take());
        Assert.Equal(0x0078D4, _engine.Requests[0].GetProperty("color").GetInt32());
        var look = _engine.Requests[1];
        Assert.Equal(("transparent", @"C:\Backdrops"), (look.GetProperty("style").GetString(), look.GetProperty("backdrops").GetString()));
        Assert.Equal(JsonValueKind.Null, look.GetProperty("wallpaper").ValueKind);
        var settings = look.GetProperty("settings").EnumerateObject().ToDictionary(one => one.Name, one => one.Value);
        Assert.Equal((16.0, "png"), (settings["style.cornerRadius"].GetDouble(), settings["output.format"].GetString()));
        Assert.True(settings["style.followSystemCorners"].GetBoolean());
        // The style is that of the image, and the others have nothing to do with it.
        Assert.DoesNotContain(settings.Keys, name => name is "style" or "style.presets" or "language" or "editor.marks.styles");
    }

    [Fact]
    public void Many_settings_count_at_once()
    {
        _engine.Take();
        var follows = new List<bool>();
        _bench.Preferences.Changed += name => follows.Add(_model.Follow(name));
        _bench.Preferences.Set(Key.Delay, 5);
        _bench.Preferences.Set(Key.CornerRadius, 20);
        _bench.Preferences.Set(Key.Backdrop, BackdropChoice.Dusk);
        Check.Same([false, true, true], follows);
        Assert.Empty(_engine.Take());
        _model.Refresh();
        _model.Refresh();
        Check.Same(["look"], _engine.Take());
        Assert.Equal(20, _engine.Requests[^1].GetProperty("settings").GetProperty("style.cornerRadius").GetDouble());
    }

    [Fact]
    public void Another_style_is_only_for_this_image()
    {
        _engine.Take();
        _model.Choose(OutputStyle.Backdrop);
        _model.Choose(OutputStyle.Backdrop);
        Check.Same(["look"], _engine.Take());
        Assert.Equal("backdrop", _engine.Requests[^1].GetProperty("style").GetString());
        Assert.Equal(OutputStyle.Transparent, _bench.Preferences.Get(Key.Style));
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void A_click_beside_a_text_only_ends_it()
    {
        BeginTyping();
        _model.Type("Hello");
        _model.Type("Hello");
        Assert.False(_model.Press(1, 1, 1));
        Check.Same(["type Hello", "end-typing Hello"], _engine.Take());
        Assert.False(_model.IsTyping);
        Assert.True(_model.Press(1, 1, 1));
        Check.Same(["press"], _engine.Take());
    }

    [Fact]
    public void A_second_click_on_a_text_opens_it_and_nothing_follows_the_pointer()
    {
        _engine.Take();
        _engine.Effects["press"] = state => state with { Typing = s_typing with { Text = "Hi" } };
        Assert.False(_model.Press(1, 1, 2));
        _model.EndTyping();
        // Nobody has typed anything, so the text stays as it was.
        Check.Same(["press", "end-typing Hi"], _engine.Take());
    }

    [Fact]
    public void Whoever_goes_on_with_something_else_has_finished_the_text()
    {
        BeginTyping();
        _model.Type("Hello");
        _model.Ask(EditorRequest.Rotate);
        Check.Same(["type Hello", "end-typing Hello", "rotate"], _engine.Take());
    }

    [Fact]
    public void A_text_can_look_different_while_it_is_typed()
    {
        BeginTyping();
        _model.Type("Hello");
        _model.Ask(EditorRequest.Choose("size", "40"));
        _model.ZoomTo(2);
        // The letters need more room now, and only whoever knows them can say how much.
        Check.Same(["type Hello", "choose", "type Hello", "zoom"], _engine.Take());
        Assert.True(_model.IsTyping);
    }

    [Fact]
    public void The_settings_remember_how_the_tools_were_used()
    {
        _bench.Take();
        _engine.Tools = "{\"arrow\":1}";
        _model.Ask(EditorRequest.Undo);
        Assert.Empty(_bench.Take());
        _model.Ask(EditorRequest.Choose("color", "blue"));
        _model.Ask(EditorRequest.Choose("color", "blue"));
        Check.Same([new FromStudio.Change("editor.marks.styles", "{\"arrow\":1}")], _bench.Take());
    }

    [Fact]
    public void A_color_comes_from_the_image_once()
    {
        _engine.Take();
        Assert.False(Perform(EditorAction.PickColor));
        _engine.State = _engine.State with { Color = 0xFF453A, Tool = "pen" };
        _model.Ask(EditorRequest.State);
        Assert.True(Perform(EditorAction.PickColor));
        Assert.Equal((true, "cross"), (_model.IsPicking, _model.PointerAt(1, 1)));
        Assert.False(_model.Press(3, 4, 1));
        Assert.False(_model.IsPicking);
        Check.Same(["state", "pick"], _engine.Take());

        // Escape only gives up what was begun last.
        Perform(EditorAction.PickColor);
        Assert.True(Perform(EditorAction.Leave));
        Assert.False(_model.IsPicking);
        Assert.Empty(_engine.Take());
    }

    [Fact]
    public void Escape_goes_back_step_by_step()
    {
        _engine.Effects["deselect"] = state => state.HasSelection ? state with { HasSelection = false } : state with { Tool = null };
        _engine.State = _engine.State with { Tool = "pen", HasSelection = true };
        _model.Ask(EditorRequest.State);
        Assert.True(Perform(EditorAction.Leave));
        Assert.Equal((false, "pen"), (_model.State.HasSelection, _model.State.Tool));
        Assert.True(Perform(EditorAction.Leave));
        Assert.Null(_model.State.Tool);
        // The window stays, whatever somebody has meant by that.
        Assert.False(Perform(EditorAction.Leave));

        _engine.Effects["begin-crop"] = state => state with { Crop = new EditorCrop("free", 100, 50) };
        _engine.Effects["end-crop"] = state => state with { Crop = null };
        Assert.True(Perform(EditorAction.Crop));
        Assert.True(Perform(EditorAction.Leave));
        Assert.False(_engine.Requests[^1].GetProperty("applies").GetBoolean());
    }

    [Fact]
    public void While_somebody_crops_the_keys_are_about_that()
    {
        _engine.Effects["begin-crop"] = state => state with { Crop = new EditorCrop("free", 100, 50), CanUndo = true, HasSelection = true };
        Perform(EditorAction.Crop);
        _engine.Take();
        Assert.True(Perform(EditorAction.Move));
        Assert.True(Perform(EditorAction.Resize));
        Assert.False(Perform(EditorAction.Undo));
        Assert.False(Perform(EditorAction.Delete));
        Assert.False(Perform(EditorAction.Tool, "pen"));
        Assert.False(Perform(EditorAction.WalkOn));
        Assert.True(Perform(EditorAction.Accept));
        Check.Same(["move", "resize", "end-crop"], _engine.Take());
        Assert.True(_engine.Requests[^1].GetProperty("applies").GetBoolean());
    }

    [Fact]
    public void A_key_with_nothing_to_do_may_mean_something_else()
    {
        _engine.Take();
        foreach (var action in new[]
        {
            EditorAction.Undo, EditorAction.Redo, EditorAction.Delete, EditorAction.Duplicate, EditorAction.Move, EditorAction.Resize,
            EditorAction.Place, EditorAction.Accept, EditorAction.Tool, EditorAction.PickColor,
        })
        {
            Assert.False(Perform(action), action.ToString());
        }
        Assert.Empty(_engine.Take());
    }

    [Fact]
    public void Behind_the_last_mark_the_key_leads_out_of_the_image()
    {
        var marks = new Queue<long?>([1, 2, 2]);
        _engine.Effects["walk"] = state => state with { Selection = marks.Dequeue(), HasSelection = true };
        Assert.True(Perform(EditorAction.WalkOn));
        Assert.True(Perform(EditorAction.WalkOn));
        Assert.False(Perform(EditorAction.WalkOn));
    }

    [Fact]
    public void Nobody_gets_an_image_that_is_not_written() => OneThread.Run(async () =>
    {
        BeginTyping("Hello");
        _engine.Writes = false;
        Assert.False(await _model.Keep());
        Assert.True(_model.State.IsUnsaved);
        // What was typed is a part of it.
        Check.Same(["end-typing Hello"], _engine.Take());

        _engine.Writes = true;
        _changes = 0;
        Assert.True(await _model.Retry());
        Assert.False(_model.State.IsUnsaved);
        Check.Same(["state"], _engine.Take());
        Assert.True(_changes > 0);
    });

    [Fact]
    public void It_shows_as_soon_as_something_was_not_written()
    {
        _model.PointerAt(1, 1);
        Assert.Equal(0, _changes);
        _engine.State = _engine.State with { IsUnsaved = true };
        _model.PointerAt(1, 1);
        _model.PointerAt(2, 2);
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void Whatever_comes_too_late_does_nothing()
    {
        BeginTyping("Hello");
        _bench.Preferences.Changed += name => _model.Follow(name);
        _bench.Preferences.Set(Key.CornerRadius, 20);
        _model.Close();
        Check.Same(["end-typing Hello", "look"], _engine.Take());
        _model.Ask(EditorRequest.Rotate);
        _model.Drag([(1, 1)], keepsShape: false, isCentered: false);
        _model.Choose(OutputStyle.Plain);
        Assert.Null(_model.PointerAt(1, 1));
        Assert.Empty(_engine.Take());
    }

    [Fact]
    public void A_smaller_image_has_fewer_pixels()
    {
        _engine.State = _engine.State with { Width = 1441, Height = 1 };
        _model.Ask(EditorRequest.State);
        Assert.Equal((1441, 1), _model.Pixels);
        _changes = 0;
        _model.Scale = 0.5;
        _model.Scale = 0.5;
        // As the program counts that makes it, and never nothing at all.
        Assert.Equal((721, 1), _model.Pixels);
        Assert.Equal(1, _changes);
        Assert.Contains(0.25, EditorModel.Scales);
    }

    [Fact]
    public void Puts_everything_away_that_is_about_marks()
    {
        _engine.Take();
        _model.PutAway();
        Assert.Empty(_engine.Take());
        _engine.State = _engine.State with { HasSelection = true };
        _model.Ask(EditorRequest.State);
        _model.PutAway();
        Check.Same(["state", "deselect"], _engine.Take());
        _engine.State = _engine.State with { Tool = "pen" };
        _model.Ask(EditorRequest.State);
        _model.PutAway();
        Check.Same(["state", "tool"], _engine.Take());
        Assert.Equal("pen", _engine.Requests[^1].GetProperty("tool").GetString());
    }

    [Fact]
    public void Knows_whether_a_button_is_down()
    {
        Assert.True(_model.Press(1, 1, 1));
        Assert.True(_model.IsPressed);
        _model.Drag([(2, 2)], keepsShape: false, isCentered: false);
        Assert.True(_model.IsPressed);
        _model.Ask(EditorRequest.Release);
        Assert.False(_model.IsPressed);
    }

    [Theory]
    [InlineData(300, 300, 40, 0, 0)]
    [InlineData(-50, 300, 40, -74, 0)]
    [InlineData(300, 480, 40, 0, 52)]
    [InlineData(300, 100, 900, 0, 76)]
    public void Scrolls_until_a_place_can_be_seen(double x, double y, double height, double across, double down)
    {
        _model.Room = (800, 600);
        _engine.State = _engine.State with { Extent = (3000, 3000), Offset = (1000, 1000), Zoom = 3, IsFitted = false };
        _model.Ask(EditorRequest.State);
        _engine.Take();
        _model.Reveal(new EditorSpot(x, y, 100, height));
        if (across == 0 && down == 0)
        {
            Assert.Empty(_engine.Take());
            return;
        }
        var view = _engine.Requests[^1];
        Assert.Equal((1000 + across, 1000 + down), (view.GetProperty("x").GetDouble(), view.GetProperty("y").GetDouble()));
    }

    [Fact]
    public void Whoever_closes_the_window_tries_once_more_to_keep_everything()
    {
        _engine.State = _engine.State with { IsUnsaved = true };
        _model.Ask(EditorRequest.Undo);
        _engine.Take();
        _model.Close();
        Check.Same(["state"], _engine.Take());
    }

    [Fact]
    public void Scrolls_as_far_as_there_is_something_to_see()
    {
        _model.Room = (400, 300);
        _engine.State = _engine.State with { Extent = (1000, 300), Offset = (50, 0), Zoom = 3, IsFitted = false };
        _model.Ask(EditorRequest.State);
        Assert.Equal((600.0, 0.0), _model.Within((900, 20)));
        Assert.Equal((0.0, 0.0), _model.Within((-10, -10)));
        _model.Settle();
        var view = _engine.Requests[^1];
        Assert.Equal((3.0, 50.0), (view.GetProperty("zoom").GetDouble(), view.GetProperty("x").GetDouble()));
        _model.ZoomTo(100);
        var zoom = _engine.Requests[^1];
        // In the middle, and not closer than the engine can go.
        Assert.Equal(8, zoom.GetProperty("zoom").GetDouble());
        Assert.Equal((200.0, 150.0), (zoom.GetProperty("x").GetDouble(), zoom.GetProperty("y").GetDouble()));
    }
}
