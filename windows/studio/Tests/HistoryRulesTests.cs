using Screenshot.Studio.History;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class HistoryActionTests
{
    [Fact]
    public void Knows_how_many_captures_something_is_for()
    {
        Assert.All(HistoryActions.All, action => Assert.False(action.Takes(0)));
        Assert.All(HistoryActions.All, action => Assert.Equal(action is not (HistoryAction.Stack or HistoryAction.Line), action.Takes(1)));
        HistoryAction[] forMany = [HistoryAction.Preview, HistoryAction.Save, HistoryAction.Reveal, HistoryAction.Delete];
        Assert.All(HistoryActions.All, action => Assert.Equal(forMany.Contains(action), action.Takes(500)));
        // There is never more than one translation on the screen.
        Assert.Equal((CaptureAction.Translate, false), (HistoryAction.Translate.Job(), HistoryAction.Translate.Takes(2)));
    }

    [Fact]
    public void No_two_actions_have_the_same_keys()
    {
        var keys = HistoryActions.All.Where(action => action.Keys().Count > 0).Select(action => string.Join('+', action.Keys())).ToList();
        Assert.Equal(keys.Count, keys.Distinct().Count());
        Assert.Equal(HistoryActions.All.Count, HistoryActions.All.Select(action => action.Title()).Distinct().Count());
    }

    [Theory]
    [InlineData("history.failed.large")]
    [InlineData("history.failed.image.note")]
    [InlineData("history.gone")]
    [InlineData("open.failed")]
    [InlineData("history.open.failed")]
    [InlineData("error.save.space")]
    [InlineData("something.new")]
    public void There_is_something_to_say_about_every_problem(string problem)
    {
        var texts = Texts.Load(Languages.English);
        var failure = HistoryFailure.Of(problem);
        Assert.Contains(failure.Title, texts);
        Assert.Contains(failure.Note, texts);
        Assert.NotEqual(failure.Title, failure.Note);
        Assert.False(HistoryFailure.IsMinor(problem));
    }
}

public sealed class PicturePlanTests
{
    private static readonly CaptureEntry s_wide = new(Entries.Id(1), default, CaptureKind.Window, 1920, 1080, 2, OutputStyle.Plain);
    private static readonly CaptureEntry s_long = new(Entries.Id(2), default, CaptureKind.Long, 1200, 12_000, 2, OutputStyle.Plain);

    private static PicturePlan Plan(CaptureEntry entry, OutputLook? look = null, bool isReduced = false) =>
        PicturePlan.Of(entry, entry.Width, entry.Height, look ?? new OutputLook(), isReduced);

    [Fact]
    public void A_picture_is_as_large_as_on_the_screen()
    {
        Assert.Equal(new PicturePlan(960, 540, 2, false), Plan(s_wide));
        Assert.Equal(new PicturePlan(1060, 640, 1, false), Plan(s_wide, new OutputLook { Room = Room.All(50) }, isReduced: true));
    }

    [Fact]
    public void The_look_lies_around_the_image()
    {
        static Box Place(OutputLook look) => PicturePlan.PlaceOf(s_wide, s_wide.Width, s_wide.Height, look);
        Assert.Equal(new Box(0, 0, 960, 540), Place(new OutputLook()));
        Assert.Equal(new Box(50, 50, 960, 540), Place(new OutputLook { Room = Room.All(50) }));
    }

    [Fact]
    public void A_window_keeps_its_own_corners_until_somebody_cuts_them_off()
    {
        var look = new OutputLook { CornerRadius = 16 };
        Assert.Equal(32, PicturePlan.CornersOf(s_wide, 1920, 1080, look));
        Assert.Equal(0, PicturePlan.CornersOf(s_wide, 1920, 1080, new OutputLook()));
        var window = s_wide with { IsShaped = true };
        Assert.Equal(16, PicturePlan.CornersOf(window, 1920, 1080, look));
        Assert.Equal(32, PicturePlan.CornersOf(window, 1080, 1920, look));
        // A small one is no pill.
        Assert.Equal(13, PicturePlan.CornersOf(window, 100, 200, look), 6);
    }

    [Fact]
    public void It_fits_into_the_window_and_never_grows()
    {
        Assert.Equal(0.5, Plan(s_wide).Fitting((480, 1000)));
        Assert.Equal(1, Plan(s_wide).Fitting((5000, 5000)));
        // Of a long one the width is what counts, and the rest is for scrolling.
        Assert.Equal(1, Plan(s_long).Fitting((1000, 700)));
        Assert.Equal(0.5, Plan(s_long).Fitting((300, 700)));
    }

    [Fact]
    public void It_can_be_looked_at_four_times_as_large()
    {
        Assert.Equal(8, PicturePlan.MostZoom(0.5));
        Assert.Equal(4, PicturePlan.MostZoom(1));
    }

    [Fact]
    public void It_has_as_many_pixels_as_somebody_sees()
    {
        var plan = Plan(s_wide);
        Assert.Equal((480, 270), plan.PixelsFor(0.5));
        Assert.Equal((1920, 1080), plan.PixelsFor(2));
        Assert.Equal((1920, 1080), plan.PixelsFor(6));
        Assert.True(plan.NeedsMore(480, 1));
        Assert.False(plan.NeedsMore(900, 0.98));
        Assert.False(plan.NeedsMore(1920, 6));
        // No graphics card takes more, and no computer should have to.
        var huge = PicturePlan.Of(s_long with { Width = 3000, Height = 60_000 }, 3000, 60_000, new OutputLook(), false).PixelsFor(2);
        Assert.InRange(huge.Height, 15_900, 16_000);
        Assert.InRange((long)huge.Width * huge.Height, 1, 16_100_000);
    }
}

public sealed class ExcludedProgramsTests
{
    [Fact]
    public void Each_line_is_a_program()
    {
        var list = new ExcludedPrograms(" keepass.exe \r\n\nMicrosoft.Edge_8wekyb3d8bbwe\nKEEPASS.EXE\n");
        Check.Same(["keepass.exe", "Microsoft.Edge_8wekyb3d8bbwe"], list.Identifiers);
        Assert.True(list.Contains("KeePass.exe"));
        list.Add("code.exe");
        list.Add("two\nlines");
        list.Add("  ");
        list.Remove("microsoft.edge_8wekyb3d8bbwe");
        Assert.Equal("keepass.exe\ncode.exe", list.Text);
        Assert.Empty(new ExcludedPrograms("").Identifiers);
    }

    [Theory]
    [InlineData(@"C:\Program Files\KeePass\KeePass.exe", "keepass.exe")]
    [InlineData("KeePass.exe", "keepass.exe")]
    [InlineData(@"C:\Program Files\", null)]
    [InlineData("", null)]
    public void A_program_is_called_like_its_file(string path, string? identifier) =>
        Assert.Equal(identifier, ExcludedPrograms.IdentifierOf(path));
}

public sealed class HistoryLimitsTests
{
    [Theory]
    [InlineData(30, 2, 90, 5, false)]
    [InlineData(30, 2, 30, 2, false)]
    [InlineData(30, 2, 0, 0, false)]
    [InlineData(30, 2, 7, 2, true)]
    [InlineData(30, 2, 90, 1, true)]
    [InlineData(0, 0, 365, 0, true)]
    [InlineData(0, 0, 0, 10, true)]
    public void Asks_only_when_something_could_go(int days, int gigabytes, int newDays, int newGigabytes, bool isStricter) =>
        Assert.Equal(isStricter, new HistoryLimits(newDays, newGigabytes).IsStricterThan(new HistoryLimits(days, gigabytes)));

    [Fact]
    public void A_limit_that_was_set_by_hand_is_on_offer_as_well()
    {
        Check.Same([7, 30, 90, 365, 0], HistoryLimits.Offered(HistoryLimits.OfferedDays, 30));
        Check.Same([7, 14, 30, 90, 365, 0], HistoryLimits.Offered(HistoryLimits.OfferedDays, 14));
        Check.Same([7, 30, 90, 365, 0], HistoryLimits.Offered(HistoryLimits.OfferedDays, 0));
    }
}
