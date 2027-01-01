using System.Text.Json;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Movies;

/// <summary>Reads what the other program answers. Whatever makes no sense is no answer.</summary>
public static class ExportReader
{
    /// <summary>In pixels. No movie is larger.</summary>
    private const int LongestSide = 1 << 16;

    private const int MostSounds = 64;

    private static readonly Names<MovieProblem> s_problems = new(
        (MovieProblem.NoMedia, "no-media"), (MovieProblem.NoCapture, "no-capture"), (MovieProblem.NoEncoder, "no-encoder"),
        (MovieProblem.SourceGone, "source-gone"), (MovieProblem.DiskFull, "disk-full"), (MovieProblem.Nothing, "nothing"),
        (MovieProblem.Other, "other"));

    private static readonly Names<MovieSound> s_sounds = new((MovieSound.System, "system"), (MovieSound.Microphone, "microphone"));

    /// <summary>Null for a line that makes no sense.</summary>
    public static FromExport? Read(ReadOnlyMemory<byte> line)
    {
        try
        {
            using var document = JsonDocument.Parse(line);
            return Read(document.RootElement);
        }
        // A member is missing, or it has another type, or a number is too large.
        catch (Exception error) when (error is JsonException or KeyNotFoundException or InvalidOperationException or FormatException)
        {
            return null;
        }
    }

    private static FromExport? Read(JsonElement message) => message.GetProperty("type").GetString() switch
    {
        "about" => Movie(message.GetProperty("movie")) is { } movie && Strip(message.GetProperty("strip")) is { } strip
            ? new FromExport.About(movie, strip)
            : null,
        "progress" => new FromExport.Progress(Math.Clamp(message.GetProperty("share").GetDouble(), 0, 1)),
        "done" => new FromExport.Done(
            message.GetProperty("bytes").GetInt64(), message.GetProperty("width").GetInt32(), message.GetProperty("height").GetInt32(),
            message.GetProperty("seconds").GetDouble()),
        "estimated" => new FromExport.Estimated(Math.Max(message.GetProperty("bytes").GetInt64(), 0)),
        // There may be problems that this version does not know.
        "failed" => new FromExport.Failed(
            s_problems.Find(message.GetProperty("problem").GetProperty("kind").GetString()) ?? MovieProblem.Other,
            message.TryGetProperty("smallest", out var bytes) && bytes.ValueKind == JsonValueKind.Number ? bytes.GetInt64() : null),
        _ => null,
    };

    private static MovieAbout? Movie(JsonElement movie)
    {
        var (seconds, rate) = (movie.GetProperty("seconds").GetDouble(), movie.GetProperty("rate").GetDouble());
        var (width, height) = (movie.GetProperty("width").GetInt32(), movie.GetProperty("height").GetInt32());
        var sounds = movie.GetProperty("sounds");
        var makesSense = double.IsFinite(seconds) && seconds > 0 && double.IsFinite(rate) && rate >= 0
            && width is > 0 and <= LongestSide && height is > 0 and <= LongestSide && sounds.GetArrayLength() <= MostSounds;
        if (!makesSense) return null;
        return new MovieAbout(
            seconds, width, height, rate, Math.Max(movie.GetProperty("bytes").GetInt64(), 0),
            [.. sounds.EnumerateArray().Select(sound => s_sounds.Find(sound.GetString()) ?? MovieSound.System)],
            !movie.TryGetProperty("hasCard", out var card) || card.ValueKind != JsonValueKind.False);
    }

    private static StripSize? Strip(JsonElement strip) =>
        strip.GetArrayLength() == 3 ? new StripSize(strip[0].GetInt32(), strip[1].GetInt32(), strip[2].GetInt32()) : null;
}
