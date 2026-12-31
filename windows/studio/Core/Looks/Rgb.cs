using System.Globalization;

namespace Screenshot.Studio.Looks;

public readonly record struct Rgb(byte Red, byte Green, byte Blue)
{
    public static Rgb Of(uint value) => new((byte)(value >> 16), (byte)(value >> 8), (byte)value);

    /// <summary><c>#RRGGBB</c>, with or without the sign in front.</summary>
    public static Rgb? Parse(string? text)
    {
        var digits = text is ['#', .. var rest] ? rest : text;
        return digits is { Length: 6 } && uint.TryParse(digits, NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture, out var value)
            ? Of(value)
            : null;
    }

    public override string ToString() => $"#{Red:X2}{Green:X2}{Blue:X2}";

    public static Rgb Between(Rgb from, Rgb to, double share) => new(
        Between(from.Red, to.Red, share), Between(from.Green, to.Green, share), Between(from.Blue, to.Blue, share));

    private static byte Between(byte from, byte to, double share) => (byte)Math.Round(from + (to - from) * share);
}
