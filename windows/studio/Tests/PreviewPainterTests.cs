using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>Draws with the real core, so its library has to be there.</summary>
public sealed unsafe class PreviewPainterTests
{
    private const int Width = 640;
    private const int Height = 360;

    private static readonly Rgb s_accent = new(0, 95, 184);

    private readonly byte[] _pixels = new byte[Width * Height * 4];
    private readonly PreviewPainter _painter = new();

    private static OutputLook OnBackdrop(BackdropChoice choice, double room = 56, double? ratio = null) => new()
    {
        CornerRadius = 16, Shadow = Shadow.System, Backdrop = Backdrop.Of(choice, "#336699", null), Room = Room.All(room), Ratio = ratio,
    };

    private Placement Paint(OutputLook look, Ground? from = null, double share = 1, Photo? photo = null)
    {
        fixed (byte* pixels = _pixels)
        {
            var ground = Ground.Of(look, photo);
            var scene = new Scene(Pose.Of(look, Width - 2, Height - 2), from ?? ground, ground, share, Paper.OfDay, s_accent);
            return _painter.Paint(scene, new Sheet(pixels, Width, Height, 1));
        }
    }

    /// <summary>Of a pixel, from 0 to 255.</summary>
    private (int Red, int Green, int Blue, int Alpha) At(int x, int y)
    {
        var at = (y * Width + x) * 4;
        return (_pixels[at + 2], _pixels[at + 1], _pixels[at], _pixels[at + 3]);
    }

    /// <summary>The core may round to the one side or to the other.</summary>
    private void Is(Rgb color, int x, int y)
    {
        var found = At(x, y);
        Assert.InRange(found.Red, color.Red - 1, color.Red + 1);
        Assert.InRange(found.Green, color.Green - 1, color.Green + 1);
        Assert.InRange(found.Blue, color.Blue - 1, color.Blue + 1);
        Assert.Equal(255, found.Alpha);
    }

    [Fact]
    public void Stays_in_the_sheet_and_in_the_middle()
    {
        OutputLook[] looks =
        [
            new(), new() { CornerRadius = 16, Shadow = Shadow.System, Room = Room.For(Shadow.System) }, OnBackdrop(BackdropChoice.Dawn),
            OnBackdrop(BackdropChoice.Paper, 160), OnBackdrop(BackdropChoice.Dusk, 16, 9.0 / 16),
            OnBackdrop(BackdropChoice.Mist, 0, 16.0 / 9),
        ];
        foreach (var look in looks)
        {
            var place = Paint(look);
            Assert.True(place.Left >= 0 && place.Top >= 0 && place.Left + place.Width <= Width && place.Top + place.Height <= Height);
            Assert.InRange(place.Left - (Width - place.Left - place.Width), -1, 1);
            Assert.InRange(place.Top - (Height - place.Top - place.Height), -1, 1);
            Assert.InRange(place.Edge, place.Top + 1, place.Top + place.Height);
        }
    }

    [Fact]
    public void Leaves_everything_around_it_transparent()
    {
        var place = Paint(OnBackdrop(BackdropChoice.Dawn, ratio: 1));
        Assert.True(place.Left > 100);
        Assert.Equal((0, 0, 0, 0), At(place.Left - 1, Height / 2));
        Assert.Equal(255, At(place.Left, Height / 2).Alpha);
        Assert.Equal(255, At(place.Left + place.Width - 1, Height / 2).Alpha);
        Assert.Equal((0, 0, 0, 0), At(place.Left + place.Width, Height / 2));
    }

    [Fact]
    public void A_solid_backdrop_has_its_color()
    {
        var place = Paint(OnBackdrop(BackdropChoice.Solid) with { Shadow = null });
        Is(Rgb.Of(0x336699), place.Left + 6, place.Top + 6);
    }

    [Fact]
    public void Transparency_shows_as_a_checkerboard()
    {
        var place = Paint(new OutputLook { CornerRadius = 16, Shadow = Shadow.System, Room = Room.For(Shadow.System) });
        var (dark, light) = (At(place.Left + 3, place.Top + 3), At(place.Left + 11, place.Top + 3));
        Assert.Equal(255, dark.Alpha);
        Assert.InRange(dark.Red, 225, 240);
        Assert.InRange(light.Red, 245, 255);
    }

    [Fact]
    public void A_picture_covers_the_backdrop()
    {
        var photo = new Photo([.. Enumerable.Repeat(new byte[] { 200, 100, 50, 255 }, 4 * 3).SelectMany(pixel => pixel)], 4, 3);
        var look = new OutputLook { Backdrop = new Backdrop.Picture("any"), Room = Room.All(56) };
        var place = Paint(look, photo: photo);
        Is(new Rgb(50, 100, 200), place.Left + 8, place.Top + 8);
        // Until it is there, a color takes its place.
        Paint(look);
        Is(Backdrop.Missing, place.Left + 8, place.Top + 8);
    }

    [Fact]
    public void One_ground_turns_into_the_next()
    {
        var look = OnBackdrop(BackdropChoice.Solid) with { Shadow = null };
        var black = new Ground.Gradient(Backdrop.Plain(new Rgb(0, 0, 0)));
        var place = Paint(look, black, 0.5);
        Is(new Rgb(0x19, 0x33, 0x4C), place.Left + 6, place.Top + 6);
        Paint(look, black, 0);
        Is(new Rgb(0, 0, 0), place.Left + 6, place.Top + 6);
    }

    [Fact]
    public void A_pose_between_two_is_between_them()
    {
        var (from, to) = (Pose.Of(OnBackdrop(BackdropChoice.Dawn, 16), 600, 300), Pose.Of(OnBackdrop(BackdropChoice.Dawn, 160), 600, 300));
        Assert.Equal(from, Pose.Between(from, to, 0));
        Assert.Equal(to.Room, Pose.Between(from, to, 1).Room);
        Assert.Equal(88, Pose.Between(from, to, 0.5).Room.Left, 1e-9);
        Assert.True(from.Zoom > to.Zoom);
    }

    [Fact]
    public void Knows_the_color_of_the_ground()
    {
        var place = Paint(OnBackdrop(BackdropChoice.Solid) with { Shadow = null });
        fixed (byte* pixels = _pixels)
        {
            var sheet = new Sheet(pixels, Width, Height, 1);
            var (red, green, blue) = PreviewPainter.Average(sheet, place.Left + 10, place.Edge + 6, place.Left + 60, place.Edge + 12);
            Assert.Equal(0x33 / 255.0, red, 0.005);
            Assert.Equal(0x66 / 255.0, green, 0.005);
            Assert.Equal(0x99 / 255.0, blue, 0.005);
        }
    }

    [Fact]
    public void Makes_files_that_begin_like_a_PNG()
    {
        var png = Png.Encode(new byte[8 * 4 * 4], 8, 4);
        Check.Same<byte>([0x89, 0x50, 0x4E, 0x47], png[..4]);
        Assert.Throws<ArgumentOutOfRangeException>(() => Png.Encode(new byte[10], 8, 4));
    }
}
