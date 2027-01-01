using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;

namespace Screenshot.Studio.Movies;

/// <summary>How many pixels the result has. The other program counts in the same way, so nobody is surprised by it.</summary>
public static class MovieSizes
{
    // The limits of windows/recording/src/job.rs, longer side first

    private static readonly (double Long, double Short) s_mostH264 = (4096, 2304);

    /// <summary>What is larger than the limit becomes as large as this.</summary>
    private static readonly (double Long, double Short) s_usualH264 = (3840, 2160);
    private static readonly (double Long, double Short) s_mostHevc = (8192, 4320);

    /// <summary>Of H.264, in pixels for each second.</summary>
    private const double Fastest = 3840.0 * 2160 * 64;

    /// <summary>A picture with everything around it, as long as nobody wants it smaller.</summary>
    /// <param name="width">Of what is left of the picture, in pixels, like the height.</param>
    /// <param name="scale">Pixels in each point, for the lengths of the look.</param>
    public static unsafe (int Width, int Height) Whole(int width, int height, OutputLook? look, double scale)
    {
        if (look is null) return (width, height);
        var room = look.RoomAround(width / scale, height / scale, scale);
        var around = new ScLook
        {
            Scale = scale, PaddingTop = room.Top, PaddingLeft = room.Left, PaddingBottom = room.Bottom, PaddingRight = room.Right,
        };
        nuint wide, high;
        Native.Check(Native.sc_look_size((nuint)width, (nuint)height, &around, &wide, &high), nameof(Native.sc_look_size));
        return ((int)wide, (int)high);
    }

    /// <summary>How wide somebody wants it who wants only a share of it, from 0 to 1.</summary>
    public static int Narrowed(int width, double share) => Math.Max(Rounded(width * share), 1);

    /// <summary>What becomes of it in this format.</summary>
    /// <param name="part">How wide it gets compared with all of it, from 0 to 1.</param>
    /// <param name="rate">Pictures in each second.</param>
    public static (int Width, int Height) Of((int Width, int Height) whole, double part, MovieFormat format, double rate)
    {
        // The other program only hears the width, and that has no fractions.
        var share = (double)Narrowed(whole.Width, part) / whole.Width;
        // Two pixels in each direction share their color in a movie.
        if (!format.IsMovie()) return (Scaled(whole.Width, 1), Scaled(whole.Height, 1));
        var (width, height) = (Scaled(whole.Width, 2), Scaled(whole.Height, 2));
        var (longer, shorter) = ((double)Math.Max(width, height), (double)Math.Min(width, height));
        var factor = format == MovieFormat.Hevc ? Fitting(s_mostHevc)
            : Fitting(s_mostH264) == 1 && (double)width * height * rate <= Fastest ? 1
            : Fitting(s_usualH264);
        return (Even(width * factor), Even(height * factor));

        int Scaled(int length, int step) => Math.Max(Rounded(length * share / step) * step, step);

        double Fitting((double Long, double Short) most) => Math.Min(Math.Min(most.Long / longer, most.Short / shorter), 1);

        static int Even(double length) => Math.Max((int)Math.Floor(length / 2 + 1e-6) * 2, 2);
    }

    private static int Rounded(double value) => (int)Math.Round(value, MidpointRounding.AwayFromZero);
}
