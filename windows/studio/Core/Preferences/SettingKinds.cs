using Screenshot.Studio.Keyboard;

namespace Screenshot.Studio.Preferences;

/// <summary>Makes settings. What one of them cannot be counts as what the app came with, or as the nearest value that it can be.</summary>
internal static class SettingKinds
{
    public static Setting<bool> Flag(string name, bool standard) => new(name, standard, raw => raw as bool? ?? standard, value => value);

    public static Setting<double> Number(string name, double standard, double least, double most) =>
        new(
            name, standard, raw => raw is double number ? Math.Clamp(number, least, most) : standard,
            value => Math.Clamp(value, least, most));

    public static Setting<int> Whole(string name, int standard, int least, int most) =>
        new(
            name, standard, raw => raw is double number ? (int)Math.Clamp(number, least, most) : standard,
            value => (double)Math.Clamp(value, least, most));

    public static Setting<string> Text(string name, string standard) =>
        new(name, standard, raw => raw as string ?? standard, value => value);

    /// <summary>One of several names.</summary>
    public static Setting<string> Known(string name, string standard, IReadOnlyList<string> names) =>
        new(name, standard, raw => raw is string one && names.Contains(one) ? one : standard, value => value);

    public static Setting<T> Choice<T>(string name, Names<T> names)
        where T : struct, Enum =>
        new(name, names.All[0], raw => names.Find(raw as string) ?? names.All[0], value => names.Of(value));

    /// <summary>One that would swallow normal typing counts as none.</summary>
    public static Setting<HotKey?> Keys(string name, HotKey? standard) => new(
        name, standard,
        raw => HotKey.TryParse(raw as string, out var key) && key.IsUsable ? key : null,
        value => value?.ToString());

    // What the user may leave to the app, which is nothing then.

    public static Setting<string?> MaybeText(string name) => new(name, null, raw => raw as string, value => value);

    public static Setting<double?> MaybeNumber(string name, double least, double most) =>
        new(name, null, raw => raw is double number ? Math.Clamp(number, least, most) : null, value => Within(value, least, most));

    public static Setting<int?> MaybeWhole(string name, int least, int most) =>
        new(name, null, raw => raw is double number ? (int)Math.Clamp(number, least, most) : null, value => Within(value, least, most));

    private static object? Within(double? value, double least, double most) =>
        value is { } number ? Math.Clamp(number, least, most) : null;
}
