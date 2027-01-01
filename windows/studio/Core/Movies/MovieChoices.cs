using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Movies;

/// <summary>What somebody has chosen for a movie, apart from the part to keep and how loud it is.</summary>
public sealed record MovieChoices
{
    /// <summary>A wider animation would be very large, so at first it is only half as wide. In pixels.</summary>
    private const int Wide = 1200;
    private const double UsualQuality = 0.8;

    private static readonly int?[] s_rates = [null, 30, 24, 15];
    private static readonly int?[] s_slowRates = [10, 15, 20, 25];
    private static readonly OutputStyle[] s_styles = [OutputStyle.Plain, OutputStyle.Backdrop];
    private static readonly OutputStyle[] s_allStyles = [OutputStyle.Plain, OutputStyle.Backdrop, OutputStyle.Transparent];

    /// <summary>How wide the result can be, compared with all of it.</summary>
    public static IReadOnlyList<double> Shares { get; } = [1, 0.75, 0.5, 0.25];

    public static IReadOnlyList<double> Speeds { get; } = [0.5, 1, 1.25, 1.5, 2, 4];

    /// <summary>In bytes. Null is for none.</summary>
    public static IReadOnlyList<long?> Limits { get; } = [null, 10_000_000, 25_000_000, 50_000_000, 100_000_000];

    public MovieFormat Format { get; init; }

    /// <summary>One of <see cref="Shares"/>.</summary>
    public double Share { get; init; } = 1;

    /// <summary>Pictures in each second, at most. Null for as many as there are.</summary>
    public int? Rate { get; init; }

    /// <summary>Of an animation, from 0 to 1.</summary>
    public double Quality { get; init; } = UsualQuality;

    public double Speed { get; init; } = 1;

    /// <summary>What is around the picture. Everything else about that is in the settings.</summary>
    public OutputStyle Style { get; init; } = OutputStyle.Plain;

    /// <summary>In bytes, one of <see cref="Limits"/>.</summary>
    public long? Limit { get; init; }

    /// <summary>What is left of the picture. Null for all of it.</summary>
    public PixelArea? Crop { get; init; }

    /// <summary>In the order of the list. Without a sound there is nothing to make a sound of.</summary>
    public static IReadOnlyList<MovieFormat> Formats(bool hasSound) =>
        [.. MovieFormats.Names.All.Where(format => hasSound || !format.IsSound())];

    public static IReadOnlyList<int?> Rates(MovieFormat format) => format.IsAnimation() ? s_slowRates : s_rates;

    public static IReadOnlyList<OutputStyle> Styles(MovieFormat format) => format.HasTransparency() ? s_allStyles : s_styles;

    /// <summary>The same in another format, as far as that is possible there.</summary>
    /// <param name="width">Of all of it, in pixels.</param>
    public MovieChoices In(MovieFormat format, int width)
    {
        var (wasAnimation, isAnimation) = (Format.IsAnimation(), format.IsAnimation());
        var changed = this with { Format = format };
        if (isAnimation != wasAnimation)
        {
            changed = changed with { Rate = isAnimation ? 15 : null, Share = isAnimation && width > Wide ? 0.5 : 1 };
        }
        if (!format.IsMovie()) changed = changed with { Limit = null };
        // Where nobody can see through, round corners need something behind them.
        var isOpaque = Style == OutputStyle.Transparent && !format.IsSound() && !format.HasTransparency();
        return isOpaque ? changed with { Style = OutputStyle.Backdrop } : changed;
    }

    /// <summary>Whether a movie in this format can stay as it is.</summary>
    public bool ChangeNothing(MovieFormat original) => this with { Quality = UsualQuality } == new MovieChoices { Format = original };
}
