using Screenshot.Studio.History;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class CaptureLayoutTests
{
    /// <summary>Three next to each other: 0 to 3 on the first day, 4 and 5 on the second, 6 to 10 on the third.</summary>
    private static readonly CaptureLayout s_three = new(600, 0, [4, 2, 5]);

    [Theory]
    [InlineData(1080, 28, 5)]
    [InlineData(600, 0, 3)]
    [InlineData(640, 16, 3)]
    [InlineData(176, 0, 1)]
    [InlineData(60, 28, 1)]
    public void As_many_as_fit_are_next_to_each_other(double width, double margin, int columns)
    {
        var layout = new CaptureLayout(width, margin, [7, 1, 12]);
        Assert.Equal(columns, layout.Columns);
        Assert.Equal(20, layout.Count);
        for (var place = 0; place < layout.Count; place++)
        {
            var cell = layout.Cell(place);
            Assert.Equal((layout.CellWidth, layout.CellHeight), (cell.Width, cell.Height));
            Assert.True(cell.Left >= margin && cell.Bottom < layout.Height);
            if (width > 232) Assert.True(cell.Right <= width - margin);
            Assert.DoesNotContain(Enumerable.Range(0, place), other => layout.Cell(other).Meets(cell));
            var heading = layout.Heading(layout.DayOf(place));
            Assert.True(cell.Top >= heading.Bottom);
        }
    }

    [Fact]
    public void Knows_what_is_in_sight()
    {
        foreach (var layout in new[] { s_three, new CaptureLayout(1080, 28, [1, 30, 2, 9]), new CaptureLayout(200, 0, [3]) })
        {
            for (var top = -400.0; top < layout.Height + 200; top += 37)
            {
                var view = new Box(0, top, layout.Width, 300);
                var seen = Enumerable.Range(0, layout.Count).Where(place => layout.Cell(place).Meets(view)).ToList();
                var (from, to) = layout.CellsBetween(view.Top, view.Bottom);
                Assert.All(seen, place => Assert.InRange(place, from, to - 1));
                // Everything else would be there for nothing.
                Assert.InRange(to - from, seen.Count, seen.Count + 2 * layout.Columns);
                Check.Same(seen, layout.Within(view));
                var (first, last) = layout.DaysBetween(view.Top, view.Bottom);
                Assert.All(seen, place => Assert.InRange(layout.DayOf(place), first, last - 1));
            }
        }
    }

    [Fact]
    public void Finds_the_capture_under_the_pointer()
    {
        for (var place = 0; place < s_three.Count; place++)
        {
            var cell = s_three.Cell(place);
            Assert.Equal(place, s_three.PlaceAt(cell.Left + cell.Width / 2, cell.Top + cell.Height / 2));
            Assert.Equal(place, s_three.PlaceAt(cell.Left, cell.Top));
            Assert.Null(s_three.PlaceAt(cell.Left + 1, cell.Bottom + 1));
        }
        // Above the first one, beside the last one of a day, and below everything.
        Assert.Null(s_three.PlaceAt(5, 5));
        Assert.Null(s_three.PlaceAt(s_three.Cell(1).Left + 5, s_three.Cell(3).Top + 5));
        Assert.Null(s_three.PlaceAt(5, s_three.Height + 50));
    }

    [Theory]
    [InlineData(Direction.Left, "0 0 1 2 3 4 5 6 7 8 9")]
    [InlineData(Direction.Right, "1 2 3 4 5 6 7 8 9 10 10")]
    [InlineData(Direction.Down, "3 3 3 4 6 7 9 10 10 9 10")]
    [InlineData(Direction.Up, "0 1 2 0 3 3 4 5 5 6 7")]
    [InlineData(Direction.First, "0 0 0 0 0 0 0 0 0 0 0")]
    [InlineData(Direction.Last, "10 10 10 10 10 10 10 10 10 10 10")]
    public void Keys_lead_from_one_to_another(Direction direction, string places) => Assert.Equal(
        places, string.Join(' ', Enumerable.Range(0, 11).Select(place => s_three.Step(place, direction, 400))));

    [Fact]
    public void A_page_is_as_far_as_the_window_reaches()
    {
        var layout = new CaptureLayout(600, 0, [90]);
        var page = 3.5 * (layout.CellHeight + 8);
        Assert.Equal(6, layout.Step(0, Direction.PageDown, page));
        Assert.Equal(7, layout.Step(13, Direction.PageUp, page));
        Assert.Equal(88, layout.Step(85, Direction.PageDown, page));
        // Even in a very low window the key does something.
        Assert.Equal(3, layout.Step(0, Direction.PageDown, 10));
        Assert.Equal(88, layout.Step(88, Direction.PageDown, page));
    }

    [Fact]
    public void Nothing_takes_no_room()
    {
        var layout = new CaptureLayout(600, 0, []);
        Assert.Equal((0, 0.0), (layout.Count, layout.Height));
        Assert.Equal((0, 0), layout.CellsBetween(0, 500));
        Assert.Equal((0, 0), layout.DaysBetween(0, 500));
        Assert.Null(layout.PlaceAt(10, 10));
        Assert.Empty(layout.Within(new Box(0, 0, 600, 500)));
    }
}

public sealed class CaptureSelectionTests
{
    private static readonly string[] s_all = ["a", "b", "c", "d", "e"];

    private readonly CaptureSelection _selection = new();
    private int _changes;

    public CaptureSelectionTests()
    {
        _selection.Follow(s_all);
        _selection.Changed += () => _changes++;
    }

    private string Chosen => string.Concat(_selection.Ids);

    [Fact]
    public void A_click_selects_one()
    {
        Assert.False(_selection.Press(1, adds: false, extends: false));
        Assert.Equal(("b", "b", 1), (Chosen, _selection.CurrentId, _selection.Count));
        Assert.False(_selection.Press(3, adds: false, extends: false));
        Assert.Equal("d", Chosen);
        Assert.Equal(2, _changes);
    }

    [Fact]
    public void Ctrl_adds_one_or_takes_it_away()
    {
        _selection.Press(1, adds: false, extends: false);
        _selection.Press(3, adds: true, extends: false);
        Assert.Equal("bd", Chosen);
        _selection.Press(1, adds: true, extends: false);
        Assert.Equal(("d", "b"), (Chosen, _selection.CurrentId));
    }

    [Fact]
    public void Shift_selects_everything_in_between()
    {
        _selection.Press(1, adds: false, extends: false);
        _selection.Press(3, adds: false, extends: true);
        Assert.Equal("bcd", Chosen);
        // From where it has begun, and not from where it is now.
        _selection.Press(0, adds: false, extends: true);
        Assert.Equal("ab", Chosen);
        _selection.Press(4, adds: true, extends: false);
        _selection.Press(3, adds: true, extends: true);
        Assert.Equal("abde", Chosen);
    }

    [Fact]
    public void Several_stay_selected_until_the_button_goes_up()
    {
        _selection.All();
        Assert.True(_selection.Press(2, adds: false, extends: false));
        Assert.Equal(("abcde", "c"), (Chosen, _selection.CurrentId));
        _selection.Release(2);
        Assert.Equal("c", Chosen);
    }

    [Fact]
    public void A_menu_is_about_what_is_selected_if_it_opens_there()
    {
        _selection.Press(1, adds: false, extends: false);
        _selection.Press(2, adds: true, extends: false);
        _selection.Point(1);
        Assert.Equal("bc", Chosen);
        _selection.Point(4);
        Assert.Equal("e", Chosen);
    }

    [Fact]
    public void A_frame_selects_what_it_touches()
    {
        _selection.Press(0, adds: false, extends: false);
        _selection.Frame([1, 2], adds: true);
        Assert.Equal("abc", Chosen);
        // It has become smaller again.
        _selection.Frame([2], adds: true);
        Assert.Equal("ac", Chosen);
        _selection.EndFrame();
        _selection.Frame([3], adds: false);
        Assert.Equal("d", Chosen);
        _selection.Frame([], adds: false);
        Assert.Equal("", Chosen);
    }

    [Fact]
    public void Arrow_keys_take_the_selection_with_them()
    {
        _selection.Walk(1, onlyMoves: false, extends: false);
        Assert.Equal("b", Chosen);
        _selection.Walk(2, onlyMoves: false, extends: true);
        Assert.Equal("bc", Chosen);
        _selection.Walk(4, onlyMoves: true, extends: false);
        Assert.Equal(("bc", "e"), (Chosen, _selection.CurrentId));
        _selection.Toggle();
        Assert.Equal("bce", Chosen);
        _selection.Toggle();
        Assert.Equal("bc", Chosen);
    }

    [Fact]
    public void What_is_gone_is_not_selected_any_more()
    {
        _selection.All();
        _selection.Walk(3, onlyMoves: true, extends: false);
        _selection.Follow(["x", "a", "d", "e"]);
        Assert.Equal(("ade", "d", (int?)2), (Chosen, _selection.CurrentId, _selection.Current));
        _selection.Follow(["x", "a"]);
        Assert.Equal(("a", null, null), (Chosen, _selection.CurrentId, _selection.Current));
        Assert.Equal((1, null), (_selection.PlaceOf("a"), _selection.PlaceOf("d")));
        _selection.None();
        Assert.Equal(0, _selection.Count);
    }

    [Fact]
    public void One_that_is_not_shown_cannot_be_selected()
    {
        _selection.Only("c");
        _selection.Only("z");
        Assert.Equal("c", Chosen);
    }
}
