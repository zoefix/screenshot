using Screenshot.Studio.Editor;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Reading;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>When the text of an image is there, and what becomes of it. All of it happens on one thread, as in the window.</summary>
public sealed class EditorTextTests
{
    private readonly FakeEngine _engine = new();
    private readonly EditorModel _model;
    private readonly EditorText _text;
    private readonly List<string> _copied = [];

    /// <summary>What is written in the image.</summary>
    private Func<CancellationToken, Task<PictureWords>> _read = _ => Task.FromResult(PictureWordsTests.Page());
    private int _reads;
    private bool _canCopy = true;

    public EditorTextTests()
    {
        _model = new EditorModel(
            _engine, new Bench().Preferences, new ToStudio.About("1", "", "", null, ""), OutputStyle.Plain, 0x0078D4);
        _text = new EditorText(_model, token =>
        {
            _reads++;
            return _read(token);
        });
        _engine.Take();
    }

    private Task<string?> Light() => _text.Light(text =>
    {
        _copied.Add(text);
        return Task.FromResult(_canCopy);
    });

    /// <summary>Something happens in the engine, and the window hears of it.</summary>
    private void Say(Func<EditorState, EditorState> change)
    {
        _engine.State = change(_engine.State);
        _model.Ask(EditorRequest.Point(0, 0));
    }

    private void Draw() => Say(state => state with { Version = state.Version + 1 });

    private static Task<PictureWords> Private() =>
        Task.FromResult(PictureWordsTests.Of(hasCode: false, ("Write to anna@example.com today", 100)));

    [Fact]
    public void Is_read_once_and_only_when_everything_is_written() => OneThread.Run(async () =>
    {
        _engine.Writes = false;
        Assert.Equal(ReadOutcome.Failed, await _text.Read());
        Assert.Equal(0, _reads);
        _engine.Writes = true;
        Assert.Equal(ReadOutcome.Found, await _text.Read());
        Assert.Equal(ReadOutcome.Found, await _text.Read());
        Assert.Equal((1, 2), (_reads, _engine.Waits));
        _text.Close();
    });

    [Fact]
    public void What_is_covered_has_no_text_any_more() => OneThread.Run(async () =>
    {
        Assert.True(_text.IsWorthReading);
        await _text.Read();
        Assert.False(_text.IsWorthReading);
        Draw();
        Assert.Null(_text.Reader.Words);
        // From now on somebody has to ask for it.
        Assert.Equal((true, false), (_text.IsWithinReach, _text.IsWorthReading));
        await _text.Read();
        Assert.Equal(2, _reads);
        _text.Close();
    });

    [Fact]
    public void Nobody_selects_text_while_they_draw() => OneThread.Run(async () =>
    {
        await _text.Read();
        Say(state => state with { Tool = "pen" });
        Assert.False(_text.IsWithinReach);
        Say(state => state with { Tool = null, Crop = new EditorCrop("free", 1, 1) });
        Assert.False(_text.IsWithinReach);
        Say(state => state with { Crop = null });
        // Nothing has changed, so it is still right.
        Assert.True(_text.IsWithinReach);
        Assert.NotNull(_text.Reader.Words);
        Assert.Equal(1, _reads);
        _text.Close();
        Assert.Equal((false, null), (_text.IsWithinReach, _text.Reader.Words));
    });

    [Fact]
    public void A_key_copies_all_of_it_and_lights_it_up() => OneThread.Run(async () =>
    {
        _engine.Effects["tool"] = state => state with { Tool = null };
        Say(state => state with { Tool = "pen" });
        Assert.Equal("read.copied", await Light());
        Assert.Equal("The first words\nsee www.example.com", Assert.Single(_copied));
        Assert.True(_text.Reader.IsLit);
        Assert.Null(_model.State.Tool);
        Assert.Null(await Light());
        Assert.False(_text.Reader.IsLit);
        Assert.Single(_copied);

        // Whoever draws wants to see all of the image.
        await Light();
        Say(state => state with { Tool = "pen" });
        Assert.False(_text.Reader.IsLit);
        _text.Close();
    });

    [Fact]
    public void Says_why_there_is_nothing_to_copy() => OneThread.Run(async () =>
    {
        _read = _ => Task.FromResult(PictureWordsTests.Page(isEmpty: true));
        Assert.Equal("read.nothing", await Light());
        Assert.False(_text.Reader.IsLit);
        Draw();
        _engine.Writes = false;
        Assert.Equal("read.failed", await Light());
        _engine.Writes = true;
        (_read, _canCopy) = (_ => Task.FromResult(PictureWordsTests.Page()), false);
        Assert.Equal("studio.problem.unknown", await Light());
        Say(state => state with { Crop = new EditorCrop("free", 1, 1) });
        Assert.Null(await Light());
        _text.Close();
    });

    [Fact]
    public void Covers_what_is_private() => OneThread.Run(async () =>
    {
        _read = _ => Private();
        _engine.Effects["cover"] = state => state with { Version = state.Version + 1, Covered = 1 };
        Assert.Equal(1, await _text.CoverSecrets());
        var place = Assert.Single(_engine.Requests[^1].GetProperty("places").EnumerateArray());
        Assert.Equal((86.0, 96.0), (place.GetProperty("x").GetDouble(), place.GetProperty("y").GetDouble()));
        // It was there a moment ago, and nobody must be able to select it now.
        Assert.Null(_text.Reader.Words);
        Assert.False(_text.IsSearching);
        _text.Close();
    });

    [Fact]
    public void Finds_nothing_where_nothing_is_private() => OneThread.Run(async () =>
    {
        Assert.Equal(0, await _text.CoverSecrets());
        _read = _ => Task.FromResult(PictureWordsTests.Page(isEmpty: true));
        Draw();
        Assert.Equal(0, await _text.CoverSecrets());
        Assert.DoesNotContain("cover", _engine.Calls);
        _engine.Writes = false;
        Draw();
        Assert.Null(await _text.CoverSecrets());

        // There is something, and the engine has no room for it.
        _engine.Writes = true;
        _read = _ => Private();
        _engine.Effects["cover"] = state => state with { Covered = 0 };
        Assert.Null(await _text.CoverSecrets());
        _text.Close();
    });

    [Fact]
    public void Begins_anew_when_the_image_is_another_one_meanwhile() => OneThread.Run(async () =>
    {
        _engine.Effects["cover"] = state => state with { Version = state.Version + 1, Covered = 1 };
        _read = _ =>
        {
            // Somebody turns it, and nothing is where it was.
            if (_reads == 1) Draw();
            return Private();
        };
        Assert.Equal(1, await _text.CoverSecrets());
        Assert.Equal(2, _reads);
        _text.Close();
    });

    [Fact]
    public void Waits_until_a_line_is_finished() => OneThread.Run(async () =>
    {
        _read = _ => Private();
        _engine.Effects["cover"] = state => state with { Version = state.Version + 1, Covered = 1 };
        _model.Press(1, 1, 1);
        var search = _text.CoverSecrets();
        while (_reads == 0) await Task.Delay(1, TestContext.Current.CancellationToken);
        Assert.True(_text.IsSearching);
        _model.Ask(EditorRequest.Release);
        Assert.Equal(1, await search);
        Check.Same(["press", "release", "cover"], _engine.Take());
        _text.Close();
    });

    [Fact]
    public void Nobody_waits_when_the_window_is_gone() => OneThread.Run(async () =>
    {
        var answer = new TaskCompletionSource<PictureWords>();
        _read = token =>
        {
            token.Register(() => answer.TrySetCanceled(token));
            return answer.Task;
        };
        var search = _text.CoverSecrets();
        while (_reads == 0) await Task.Delay(1, TestContext.Current.CancellationToken);
        _text.Close();
        Assert.Null(await search);
    });
}
