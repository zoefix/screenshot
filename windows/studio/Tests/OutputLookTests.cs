using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>With the same numbers as the tests of the app for macOS (OutputLookTests.swift): images have to look the same.</summary>
public sealed unsafe class OutputLookTests
{
    private readonly Bench _bench = new();

    private OutputLook Look(OutputStyle style) => OutputLook.Of(StyleSettings.Of(_bench.Preferences), style);

    /// <summary>What the core makes of an image of so many pixels.</summary>
    private static (double Width, double Height) Canvas(OutputLook look, int width, int height, double scale)
    {
        var room = look.RoomAround(width / scale, height / scale, scale);
        var described = new ScLook
        {
            Scale = scale, PaddingTop = room.Top, PaddingLeft = room.Left, PaddingBottom = room.Bottom, PaddingRight = room.Right,
        };
        nuint wide, high;
        Native.Check(Native.sc_look_size((nuint)width, (nuint)height, &described, &wide, &high), nameof(Native.sc_look_size));
        return (wide, high);
    }

    [Theory]
    [InlineData(OutputRatio.Free)]
    [InlineData(OutputRatio.Square)]
    [InlineData(OutputRatio.FourThree)]
    [InlineData(OutputRatio.ThreeTwo)]
    [InlineData(OutputRatio.Wide)]
    [InlineData(OutputRatio.Portrait)]
    [InlineData(OutputRatio.Tall)]
    public void The_finished_image_has_the_ratio(OutputRatio ratio)
    {
        var free = new OutputLook { Room = Room.All(56) };
        var look = free with { Ratio = ratio.Value() };
        (int, int, double)[] images =
            [(960, 540, 2), (540, 960, 2), (1, 1, 1), (333, 4001, 2), (2879, 101, 1.5), (5120, 2880, 2), (77, 50, 0.31)];
        foreach (var (width, height, scale) in images)
        {
            var (before, after) = (Canvas(free, width, height, scale), Canvas(look, width, height, scale));
            Assert.True(after.Width >= before.Width && after.Height >= before.Height, "nothing is cut off");
            Assert.True(after.Width == before.Width || after.Height == before.Height, "it grows in one direction only");
            if (ratio.Value() is not { } value)
            {
                Assert.Equal(before, after);
                continue;
            }
            var difference = Math.Min(Math.Abs(after.Width - after.Height * value), Math.Abs(after.Height - after.Width / value));
            Assert.True(difference <= 1, $"{width} × {height} became {after}");
        }
    }

    [Fact]
    public void The_image_stays_in_the_middle()
    {
        var look = new OutputLook { Room = Room.All(56), Ratio = 1 };
        var (wide, high) = (look.RoomAround(480, 271, 2), look.RoomAround(271, 480, 2));
        Assert.True(wide.Left == 56 && wide.Right == 56 && wide.Top == wide.Bottom && wide.Top > 56);
        Assert.True(high.Top == 56 && high.Bottom == 56 && high.Left == high.Right && high.Left > 56);
    }

    /// <summary>Otherwise a preview would show something else than the file.</summary>
    [Theory]
    [InlineData(0.05)]
    [InlineData(0.4)]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    public void A_very_long_image_keeps_its_shape_at_any_scale(double scale)
    {
        var look = new OutputLook { Room = Room.All(56), Ratio = 16.0 / 9 };
        Assert.Equal(look.Room, look.RoomAround(1200, 9000, scale));
        Assert.NotEqual(look.Room, look.RoomAround(1200, 4000, scale));
    }

    [Theory]
    [InlineData(double.NaN)]
    [InlineData(double.PositiveInfinity)]
    [InlineData(0)]
    [InlineData(-1)]
    public void Nonsense_is_no_ratio(double ratio)
    {
        var look = new OutputLook { Room = Room.All(10), Ratio = ratio };
        Assert.Equal(look.Room, look.RoomAround(100, 100, 1));
    }

    /// <summary>The numbers in spec/UI.md 3.</summary>
    [Fact]
    public void At_first_the_shadow_has_half_the_room_of_a_system_window()
    {
        var look = Look(OutputStyle.Transparent);
        Assert.Equal(new Shadow(10, 9, 0.715 * 0.75), look.Shadow);
        Assert.Equal(new Room(19, 28, 37, 28), look.Room);
        _bench.Confirm(Key.ShadowRoom, OutputLook.MostShadowRoom);
        var system = Look(OutputStyle.Transparent);
        Assert.Equal(56, OutputLook.MostShadowRoom);
        Assert.Equal(Shadow.System, system.Shadow);
        Assert.Equal(new Room(38, 56, 74, 56), system.Room);
    }

    [Theory]
    [InlineData("system", 1)]
    [InlineData("system", 13)]
    [InlineData("system", 28)]
    [InlineData("system", 56)]
    [InlineData("soft", 1)]
    [InlineData("soft", 13)]
    [InlineData("soft", 28)]
    [InlineData("soft", 56)]
    public void The_shadow_fills_its_room(string choice, double room)
    {
        _bench.Confirm(Key.Shadow, choice);
        _bench.Confirm(Key.ShadowRoom, room);
        var look = Look(OutputStyle.Transparent);
        var (cast, own) = (look.Shadow!, Shadow.Of(Choices.Shadows.Find(choice)!.Value)!);
        Assert.Equal(room, cast.Reach, 1e-9);
        Assert.Equal(room, look.Room.Left, 1e-9);
        Assert.Equal(look.Room.Left, look.Room.Right);
        Assert.Equal(own.OffsetY / own.Sigma, cast.OffsetY / cast.Sigma, 1e-9);
        if (cast.Reach < own.Reach - 1e-9) Assert.InRange(cast.Opacity, own.Opacity / 2, own.Opacity * 0.999);
        else Assert.Equal(own.Opacity, cast.Opacity);
        Assert.Equal(2 * cast.OffsetY, look.Room.Bottom - look.Room.Top, 1e-9);
        Assert.True(look.Room.Top > 0);
    }

    [Fact]
    public void Without_room_there_is_no_shadow_and_without_a_shadow_no_room()
    {
        _bench.Confirm(Key.ShadowRoom, 0.0);
        var tight = Look(OutputStyle.Transparent);
        Assert.Equal(new OutputLook { CornerRadius = OutputLook.SystemCornerRadius }, tight);
        _bench.Confirm(Key.ShadowRoom, 56.0);
        _bench.Confirm(Key.Shadow, "none");
        Assert.Equal(tight, Look(OutputStyle.Transparent));
    }

    [Theory]
    [InlineData(-5, 0)]
    [InlineData(900, 56)]
    public void There_is_a_limit_to_the_room(double stored, double room)
    {
        _bench.Confirm(Key.ShadowRoom, stored);
        Assert.Equal(room, Look(OutputStyle.Transparent).Room.Left);
    }

    [Fact]
    public void The_room_belongs_to_transparent_images()
    {
        var before = Look(OutputStyle.Backdrop);
        _bench.Confirm(Key.ShadowRoom, 5.0);
        Assert.Equal(before, Look(OutputStyle.Backdrop));
        Assert.Equal(Shadow.System, before.Shadow);
        Assert.Equal(new OutputLook(), Look(OutputStyle.Plain));
    }

    [Fact]
    public void Ratio_and_watermark_belong_to_the_backdrop()
    {
        _bench.Confirm(Key.Ratio, "1:1");
        _bench.Confirm(Key.Watermark, "  Aurora \n");
        foreach (var style in new[] { OutputStyle.Transparent, OutputStyle.Plain })
        {
            var other = Look(style);
            Assert.True(other.Ratio is null && other.Watermark is null && other.Backdrop is null);
        }
        var look = Look(OutputStyle.Backdrop);
        Assert.Equal(1, look.Ratio);
        Assert.Equal("Aurora", look.Watermark);
    }

    [Fact]
    public void A_picture_of_the_user_is_a_backdrop()
    {
        var name = Guid.NewGuid().ToString();
        _bench.Confirm(Key.Backdrop, "picture");
        _bench.Confirm(Key.BackdropPicture, name);
        var look = Look(OutputStyle.Backdrop);
        Assert.Equal(new Backdrop.Picture(name), look.Backdrop);
        // Until somebody has loaded it, and for good when that is not possible.
        var missing = Assert.IsType<Ground.Gradient>(Ground.Of(look, null));
        Assert.Equal(Backdrop.Plain(Rgb.Of(0x3A3D46)), missing.Colors);
    }

    [Fact]
    public void Small_images_get_smaller_corners()
    {
        var look = new OutputLook { CornerRadius = 30 };
        Assert.Equal(30, look.CornerRadiusFor(450, 900));
        Assert.Equal(13, look.CornerRadiusFor(900, 100), 1e-9);
    }
}

public sealed class RgbTests
{
    [Theory]
    [InlineData("#E8ECF4", 0xE8, 0xEC, 0xF4)]
    [InlineData("0a7bc3", 0x0A, 0x7B, 0xC3)]
    public void Reads_colors(string text, int red, int green, int blue) =>
        Assert.Equal(new Rgb((byte)red, (byte)green, (byte)blue), Rgb.Parse(text));

    [Theory]
    [InlineData("red")]
    [InlineData("#12345")]
    [InlineData("#1234567")]
    [InlineData("# 12345")]
    [InlineData("")]
    [InlineData(null)]
    public void Everything_else_is_none(string? text) => Assert.Null(Rgb.Parse(text));

    [Fact]
    public void Is_written_the_way_it_is_read() => Assert.Equal("#0A7BC3", Rgb.Of(0x0A7BC3).ToString());

    [Fact]
    public void There_are_colors_between_colors()
    {
        var (from, to) = (new Rgb(0, 200, 10), new Rgb(100, 0, 10));
        Assert.Equal(from, Rgb.Between(from, to, 0));
        Assert.Equal(new Rgb(25, 150, 10), Rgb.Between(from, to, 0.25));
        Assert.Equal(to, Rgb.Between(from, to, 1));
    }
}
