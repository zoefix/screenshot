using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Looks;

/// <summary>Lengths are points.</summary>
public sealed record Shadow(double Sigma, double OffsetY, double Opacity)
{
    /// <summary>Measured from the shadow of a system window on macOS (spec/UI.md 3), so that images look the same everywhere.</summary>
    public static Shadow System { get; } = new(20, 18, 0.715);

    public static Shadow Soft { get; } = new(14, 8, 0.3);

    /// <summary>How far it reaches to the left and to the right before it is invisible.</summary>
    public double Reach => Sigma * 2.8;

    public static Shadow? Of(ShadowChoice choice) => choice switch
    {
        ShadowChoice.System => System,
        ShadowChoice.Soft => Soft,
        _ => null,
    };

    /// <summary>
    /// The same shadow, larger or smaller as a whole, so that it reaches this far and nothing cuts it off. A smaller one is lighter as
    /// well, or it would look like a border. Null when nothing is left.
    /// </summary>
    public Shadow? Reaching(double distance)
    {
        if (distance <= 0) return null;
        var factor = distance / Reach;
        return new Shadow(Sigma * factor, OffsetY * factor, Opacity * (1 + Math.Min(factor, 1)) / 2);
    }
}
