using Screenshot.Studio.Editor;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class MovieRulesTests
{
    [Theory]
    [InlineData(0, "0:00.0")]
    [InlineData(62.44, "1:02.4")]
    [InlineData(59.99, "0:59.9")]
    [InlineData(0.3, "0:00.3")]
    [InlineData(4.1, "0:04.1")]
    [InlineData(3723.5, "62:03.5")]
    [InlineData(-5, "0:00.0")]
    [InlineData(double.NaN, "0:00.0")]
    public void Times_have_tenths(double seconds, string text) => Assert.Equal(text, MovieTimes.Text(seconds));

    // Sizes, which the other program counts in the same way (windows/movie/src/shape.rs and windows/recording/src/job.rs)

    [Fact]
    public void Movies_have_even_sizes_and_animations_any()
    {
        Assert.Equal((1922, 1082), MovieSizes.Of((1921, 1081), 1, MovieFormat.H264, 60));
        Assert.Equal((1440, 810), MovieSizes.Of((1920, 1080), 0.75, MovieFormat.H264, 60));
        Assert.Equal((480, 270), MovieSizes.Of((1920, 1080), 0.25, MovieFormat.Gif, 15));
        Assert.Equal((333, 167), MovieSizes.Of((666, 333), 0.5, MovieFormat.Webp, 15));
        Assert.Equal((2, 2), MovieSizes.Of((1, 1), 0.25, MovieFormat.Hevc, 60));
    }

    [Fact]
    public void What_players_cannot_do_gets_smaller()
    {
        Assert.Equal((3840, 2160), MovieSizes.Of((5120, 2880), 1, MovieFormat.H264, 60));
        Assert.Equal((3440, 1440), MovieSizes.Of((3440, 1440), 1, MovieFormat.H264, 60));
        Assert.Equal((2160, 3840), MovieSizes.Of((2880, 5120), 1, MovieFormat.H264, 60));
        Assert.Equal((5120, 2880), MovieSizes.Of((5120, 2880), 1, MovieFormat.Hevc, 60));
    }

    // Keys

    [Theory]
    [InlineData(0x20, Modifiers.None, MovieAction.Play, null)]
    [InlineData(0x25, Modifiers.None, MovieAction.StepBack, null)]
    [InlineData(0x27, Modifiers.None, MovieAction.StepOn, null)]
    [InlineData(0x49, Modifiers.None, MovieAction.SetStart, null)]
    [InlineData(0x4F, Modifiers.None, MovieAction.SetEnd, null)]
    [InlineData(0x4B, Modifiers.Control, MovieAction.Crop, MovieAction.Crop)]
    [InlineData(0x53, Modifiers.Control, MovieAction.Save, MovieAction.Save)]
    [InlineData(0x1B, Modifiers.None, MovieAction.Leave, MovieAction.Leave)]
    [InlineData(0x53, Modifiers.None, null, null)]
    [InlineData(0x49, Modifiers.Alt, null, null)]
    public void Lists_and_fields_keep_their_keys(int key, Modifiers held, MovieAction? elsewhere, MovieAction? inPane)
    {
        Assert.Equal(elsewhere, MovieKeys.Find((ushort)key, held, isInPane: false));
        Assert.Equal(inPane, MovieKeys.Find((ushort)key, held, isInPane: true));
    }

    // Names of files

    [Theory]
    [InlineData("", "Recording.mp4")]
    [InlineData("Recording.mp4", "Recording 2.mp4")]
    [InlineData("Recording.mp4|Recording 2.mp4|Recording 3.mp4", "Recording 4.mp4")]
    [InlineData("Recording 2.mp4", "Recording.mp4")]
    public void Nothing_that_is_there_is_replaced(string taken, string name)
    {
        var names = taken.Split('|');
        var free = MovieFiles.Free("folder", "Recording", ".mp4", place => names.Contains(Path.GetFileName(place)));
        Assert.Equal(Path.Combine("folder", name), free);
    }

    // Cropping, by the same rules as in the editor (windows/editor/src/area.rs)

    private static CropBox Pulled(
        (double X, double Y) from, (double X, double Y) to, bool keepsShape = false, bool isCentered = false)
    {
        var frame = new CropFrame(new CropBox(50, 20, 80, 40), new CropBox(0, 0, 200, 100));
        Assert.True(frame.Press(from.X, from.Y, 8));
        frame.Drag(to.X, to.Y, keepsShape, isCentered);
        frame.Release();
        return frame.Area;
    }

    [Fact]
    public void An_area_moves_as_far_as_there_is_room()
    {
        Assert.Equal(new CropBox(60, 25, 80, 40), Pulled((90, 40), (100, 45)));
        Assert.Equal(new CropBox(120, 0, 80, 40), Pulled((90, 40), (500, -50)));
    }

    [Fact]
    public void Corners_and_sides_can_be_pulled()
    {
        Assert.Equal(new CropBox(50, 20, 100, 70), Pulled((130, 60), (150, 90)));
        Assert.Equal(new CropBox(30, 20, 100, 40), Pulled((51, 40), (30, 70)));
        // Beyond the other side.
        Assert.Equal(new CropBox(130, 20, 10, 40), Pulled((50, 40), (140, 40)));
        Assert.False(new CropFrame(new CropBox(50, 20, 80, 40), new CropBox(0, 0, 200, 100)).Press(10, 10, 8));
    }

    [Fact]
    public void An_area_keeps_its_shape_or_its_middle()
    {
        Assert.Equal(new CropBox(50, 20, 120, 60), Pulled((130, 60), (170, 60), keepsShape: true));
        // There is no room for more in the direction of the pointer.
        var wide = Pulled((130, 60), (200, 100), keepsShape: true);
        Assert.Equal((2.0, 200.0), (wide.Width / wide.Height, wide.Right));
        Assert.Equal(new CropBox(40, 20, 100, 40), Pulled((130, 40), (140, 40), isCentered: true));
    }

    [Fact]
    public void What_is_left_has_even_numbers()
    {
        var crop = new CropModel(new PixelArea(0, 0, 1921, 1081), 1921, 1081);
        // The last line of pixels goes in any movie.
        Assert.True(crop.IsWhole);
        Assert.True(crop.Press(0, 0, 10));
        crop.Drag(33.3, 21.8, keepsShape: false, isCentered: false);
        crop.Release();
        Assert.Equal(new PixelArea(34, 22, 1886, 1058), crop.Area);
        crop.Nudge(-1000, 1000);
        Assert.Equal((0, 1080), (crop.Area.Left, crop.Area.Top + crop.Area.Height));
        crop.Grow(-5000, -5000);
        Assert.Equal((16, 16), (crop.Area.Width, crop.Area.Height));
        crop.Grow(5000, 5000);
        Assert.Equal((1920, 1080), (crop.Area.Left + crop.Area.Width, crop.Area.Top + crop.Area.Height));
    }

    [Fact]
    public void Proportions_stay()
    {
        var crop = new CropModel(new PixelArea(0, 0, 1920, 1080), 1920, 1080);
        foreach (var ratio in CropRatios.All)
        {
            crop.Reset();
            crop.Choose(ratio);
            crop.Grow(-200, 0);
            var (width, height) = ((double)crop.Area.Width, (double)crop.Area.Height);
            double? shape = ratio switch
            {
                "free" => null,
                "square" => 1,
                "four-three" => 4.0 / 3,
                "three-two" => 1.5,
                "tall" => 9.0 / 16,
                _ => 16.0 / 9,
            };
            if (shape is { } wanted) Assert.InRange(width / height, wanted * 0.99, wanted * 1.01);
            else Assert.Equal((1720.0, 1080.0), (width, height));
        }
    }
}

/// <summary>Draws with the real core, so its library has to be there.</summary>
public sealed unsafe class SurroundPainterTests
{
    private const double Width = 320;
    private const double Height = 180;

    // Of the sheet, in pixels
    private const int Wide = 640;
    private const int High = 400;

    private static (byte[] Pixels, Placement Whole, PixelArea Movie) Paint(OutputLook look, double zoom, double density)
    {
        var room = look.RoomAround(Width, Height, 1);
        var pose = new Pose(
            zoom, look.CornerRadiusFor(Width, Height), room, look.Shadow?.Sigma ?? 0, look.Shadow?.OffsetY ?? 0, look.Shadow?.Opacity ?? 0);
        var pixels = new byte[Wide * High * 4];
        fixed (byte* start = pixels)
        {
            var (whole, movie) = new SurroundPainter().Paint(
                Width, Height, pose, Ground.Of(look, null), Paper.OfDay, new Sheet(start, Wide, High, density));
            return (pixels, whole, movie);
        }
    }

    [Theory]
    [InlineData(1, 1)]
    [InlineData(0.63, 1.5)]
    [InlineData(0.4, 2)]
    public void The_movie_shows_through_a_hole_with_round_corners(double zoom, double density)
    {
        var look = new OutputLook
        {
            CornerRadius = 16, Shadow = Shadow.System, Backdrop = Backdrop.Of(BackdropChoice.Dawn, null, null), Room = Room.All(56),
        };
        var (pixels, whole, movie) = Paint(look, zoom, density);
        byte Opacity(int x, int y) => pixels[(y * Wide + x) * 4 + 3];
        Assert.InRange(movie.Width, Width * zoom * density - 3, Width * zoom * density + 1);
        Assert.Equal(0, Opacity(movie.Left + movie.Width / 2, movie.Top + movie.Height / 2));
        Assert.Equal(0, Opacity(movie.Left + movie.Width / 2, movie.Top));
        // The corners belong to what is around it, and so does everything outside.
        Assert.Equal(255, Opacity(movie.Left, movie.Top));
        Assert.Equal(255, Opacity(movie.Left + movie.Width - 1, movie.Top + movie.Height - 1));
        Assert.Equal(255, Opacity(movie.Left - 1, movie.Top + movie.Height / 2));
        Assert.Equal(255, Opacity(whole.Left, whole.Top));
        Assert.Equal(0, Opacity(whole.Left - 1, whole.Top));
        Assert.Equal(whole.Edge, movie.Top + movie.Height);
    }

    [Fact]
    public void No_color_is_stronger_than_its_pixel_is_opaque()
    {
        OutputLook[] looks =
        [
            new() { CornerRadius = 30, Shadow = Shadow.System, Room = Room.For(Shadow.System) }, new() { CornerRadius = 30 },
        ];
        foreach (var look in looks)
        {
            var (pixels, _, _) = Paint(look, 1, 1);
            for (var at = 0; at < pixels.Length; at += 4)
            {
                Assert.True(Math.Max(pixels[at], Math.Max(pixels[at + 1], pixels[at + 2])) <= pixels[at + 3]);
            }
        }
    }
}
