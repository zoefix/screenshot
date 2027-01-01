using System.Buffers;
using System.Text;
using System.Text.Json;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Looks;

/// <summary>A look under a name, to come back to it.</summary>
public sealed record StylePreset(string Name, OutputStyle Style, StyleSettings Settings)
{
    public OutputLook Look => OutputLook.Of(Settings, Style);
}

/// <summary>The looks that the user has kept. Stored as JSON in a text, the same way as on macOS.</summary>
public sealed class StylePresets
{
    public const int Limit = 20;

    /// <summary>In characters.</summary>
    public const int LongestName = 30;

    /// <summary>In characters of the text. Nobody keeps that much.</summary>
    private const int LongestText = 1 << 20;

    private readonly List<StylePreset> _all = [];

    /// <summary>In the order in which they were added.</summary>
    public IReadOnlyList<StylePreset> All => _all;

    public bool IsFull => _all.Count >= Limit;

    /// <summary>Like Windows, this makes no difference between capital and small letters.</summary>
    public StylePreset? this[string name] => _all.Find(preset => IsSame(preset.Name, name));

    public static StylePresets Of(PreferenceModel preferences) => Read(preferences.Get(Key.Presets)) ?? new StylePresets();

    /// <summary>Adds a look, or changes the one with this name. False when it has no name or there is no room for it.</summary>
    public bool Keep(StylePreset preset)
    {
        var name = Cleaned(preset.Name);
        if (name.Length == 0) return false;
        preset = preset with { Name = name };
        var index = _all.FindIndex(known => IsSame(known.Name, name));
        if (index >= 0) _all[index] = preset;
        else if (IsFull) return false;
        else _all.Add(preset);
        return true;
    }

    public void Remove(string name) => _all.RemoveAll(preset => preset.Name == name);

    public void StoreIn(PreferenceModel preferences) => preferences.Set(Key.Presets, Write());

    public static string Cleaned(string name) =>
        Characters.First(string.Join(' ', name.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)), LongestName).Trim();

    /// <summary>To begin with, because hardly anybody wants to think about a name for long.</summary>
    /// <param name="name">Makes one from a number.</param>
    public string FreeName(Func<int, string> name)
    {
        // One more than there can be.
        var names = Enumerable.Range(1, Limit + 1).Select(name).ToList();
        return names.Find(free => this[free] is null) ?? names[0];
    }

    /// <summary>Null when it is nothing of the kind. What cannot be understood in it is left out, and the others stay.</summary>
    public static StylePresets? Read(string text)
    {
        if (text.Length > LongestText) return null;
        try
        {
            using var document = JsonDocument.Parse(text);
            if (document.RootElement.ValueKind != JsonValueKind.Array) return null;
            var presets = new StylePresets();
            foreach (var entry in document.RootElement.EnumerateArray())
            {
                // Whichever of two has a name first has it.
                if (Preset(entry) is { } preset && presets[Cleaned(preset.Name)] is null) presets.Keep(preset);
            }
            return presets;
        }
        catch (JsonException)
        {
            return null;
        }
    }

    public string Write()
    {
        var text = new ArrayBufferWriter<byte>(1024);
        using (var writer = new Utf8JsonWriter(text))
        {
            writer.WriteStartArray();
            foreach (var preset in _all) Write(writer, preset);
            writer.WriteEndArray();
        }
        return Encoding.UTF8.GetString(text.WrittenSpan);
    }

    private static bool IsSame(string one, string other) => string.Equals(one, other, StringComparison.OrdinalIgnoreCase);

    private static StylePreset? Preset(JsonElement entry)
    {
        try
        {
            if (Choices.Styles.Find(entry.GetProperty("style").GetString()) is not { } style) return null;
            if (Settings(entry.GetProperty("settings")) is not { IsComplete: true } settings) return null;
            if (style == OutputStyle.Transparent && settings.ShadowRoom is null)
            {
                // Kept before there was a choice, and it has to look the same as then.
                settings = settings with { ShadowRoom = Shadow.Of(settings.Shadow)?.Reach };
            }
            return entry.GetProperty("name").GetString() is { } name ? new StylePreset(name, style, settings) : null;
        }
        // Something is missing, or it has another type.
        catch (Exception error) when (error is KeyNotFoundException or InvalidOperationException or FormatException)
        {
            return null;
        }
    }

    private static StyleSettings? Settings(JsonElement stored)
    {
        if (Choices.Shadows.Find(stored.GetProperty("shadow").GetString()) is not { } shadow
            || Choices.Backdrops.Find(stored.GetProperty("backdrop").GetString()) is not { } backdrop
            || Choices.Ratios.Find(stored.GetProperty("ratio").GetString()) is not { } ratio)
        {
            return null;
        }
        return new StyleSettings
        {
            FollowsSystemCorners = stored.GetProperty("followsSystemCorners").GetBoolean(),
            CornerRadius = stored.GetProperty("cornerRadius").GetDouble(),
            Shadow = shadow,
            ShadowRoom = stored.TryGetProperty("shadowRoom", out var room) && room.ValueKind != JsonValueKind.Null
                ? room.GetDouble()
                : null,
            Backdrop = backdrop,
            Color = stored.TryGetProperty("color", out var color) ? color.GetString() : null,
            Picture = stored.TryGetProperty("picture", out var picture) ? picture.GetString() : null,
            Padding = stored.GetProperty("padding").GetDouble(),
            Ratio = ratio,
            Watermark = stored.GetProperty("watermark").GetString() ?? "",
        };
    }

    private static void Write(Utf8JsonWriter writer, StylePreset preset)
    {
        var settings = preset.Settings;
        writer.WriteStartObject();
        writer.WriteString("name", preset.Name);
        writer.WriteString("style", Choices.Styles.Of(preset.Style));
        writer.WriteStartObject("settings");
        writer.WriteBoolean("followsSystemCorners", settings.FollowsSystemCorners);
        writer.WriteNumber("cornerRadius", settings.CornerRadius);
        writer.WriteString("shadow", Choices.Shadows.Of(settings.Shadow));
        if (settings.ShadowRoom is { } room) writer.WriteNumber("shadowRoom", room);
        writer.WriteString("backdrop", Choices.Backdrops.Of(settings.Backdrop));
        if (settings.Color is { } color) writer.WriteString("color", color);
        if (settings.Picture is { } picture) writer.WriteString("picture", picture);
        writer.WriteNumber("padding", settings.Padding);
        writer.WriteString("ratio", Choices.Ratios.Of(settings.Ratio));
        writer.WriteString("watermark", settings.Watermark);
        writer.WriteEndObject();
        writer.WriteEndObject();
    }
}
