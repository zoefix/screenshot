using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Movies;

public enum MoviePhase
{
    Loading,
    Ready,
    Failed,
}

/// <summary>
/// A movie in its window: which part of it stays, what becomes of it, and how large that is going to be. Knows nothing about whoever shows
/// and plays it. Opening it and making something of it is in the other part. Belongs to a single thread.
/// </summary>
/// <param name="movie">The path of its file.</param>
/// <param name="fileOf">Finds the file with the picture of a backdrop, if it has one.</param>
/// <param name="note">Gets what went wrong without anybody having to do something about it.</param>
public sealed partial class MovieModel(
    string movie, IMovieWorker worker, PreferenceModel preferences, Func<Backdrop?, string?> fileOf, Action<Exception> note)
{
    /// <summary>In seconds. Nothing shorter can be cut out.</summary>
    public const double Shortest = 0.2;

    /// <summary>Full volume is easy to find again. In percent.</summary>
    private const double Near = 4;

    private double[] _volumes = [];

    /// <summary>What the movie is now, as far as anybody knows.</summary>
    private MovieFormat _original;

    /// <summary>Anything but the playhead is not as it was before.</summary>
    public event Action? Changed;

    /// <summary>The playhead is somewhere else.</summary>
    public event Action? Moved;

    /// <summary>The path of the file. Another one when the movie was replaced.</summary>
    public string Movie { get; private set; } = movie;

    public MoviePhase Phase { get; private set; }

    /// <summary>Null until the movie is open.</summary>
    public MovieAbout? About { get; private set; }

    public MovieStrip Strip { get; private set; } = MovieStrip.None;

    public MovieChoices Choices { get; private set; } = new();

    /// <summary>What somebody is cropping right now.</summary>
    public CropModel? Cropping { get; private set; }

    /// <summary>The part to keep, in seconds.</summary>
    public double Start { get; private set; }

    public double End { get; private set; }

    /// <summary>Where the playhead is, in seconds.</summary>
    public double Time { get; private set; }

    /// <summary>Of the whole movie.</summary>
    public double Seconds => About?.Seconds ?? 0;

    /// <summary>Of the result, in seconds.</summary>
    public double Length => (End - Start) / Choices.Speed;

    public bool HasSound => _volumes.Length > 0;

    /// <summary>For each sound, from 0 to 1.5.</summary>
    public IReadOnlyList<double> Volumes => _volumes;

    public bool IsWhole => Start == 0 && End == Seconds;

    /// <summary>The file is what is asked for already.</summary>
    public bool IsUnchanged => IsWhole && Choices.ChangeNothing(_original) && _volumes.All(volume => volume == 1);

    /// <summary>From one picture to the next, in seconds. While nothing happens on a screen there are hardly any.</summary>
    public double Step => 1 / Math.Clamp(About?.Rate ?? 30, 30, 240);

    // The picture

    /// <summary>Pixels for each point of the screen that the window is on.</summary>
    public double Density { get; set; } = 1;

    /// <summary>
    /// Pixels for each point of the movie, which it does not say itself. Most of them are from this screen, so the settings know it.
    /// </summary>
    public double Scale => preferences.Get(Key.RecordScale) == ImageScale.Native ? Density : 1;

    /// <summary>What is left of the picture.</summary>
    public PixelArea Area => Choices.Crop ?? new PixelArea(0, 0, About?.Width ?? 16, About?.Height ?? 9);

    /// <summary>What is around it. Null for nothing.</summary>
    public OutputLook? Look => Choices.Style == OutputStyle.Plain || Choices.Format.IsSound()
        ? null
        : OutputLook.Of(StyleSettings.Of(preferences), Choices.Style);

    /// <summary>The size of the result in pixels, if it is so wide compared with all of it.</summary>
    public (int Width, int Height) SizeAt(double share) => MovieSizes.Of(Whole, share, Choices.Format, Choices.Rate ?? 60);

    private (int Width, int Height) Whole => MovieSizes.Whole(Area.Width, Area.Height, Look, Scale);

    public MovieJob Job => new()
    {
        Start = Start > 0 ? Start : null,
        End = End < Seconds ? End : null,
        Crop = Choices.Crop,
        Speed = Choices.Speed,
        Volumes = _volumes.All(volume => volume == 1) ? [] : [.. _volumes],
        Format = Choices.Format,
        Width = Choices.Share < 1 ? MovieSizes.Narrowed(Whole.Width, Choices.Share) : null,
        Rate = Choices.Rate,
        Quality = Choices.Quality,
        LargestSize = Choices.Limit,
        Look = Look,
        Scale = Look is null ? 1 : Scale,
    };

    // What somebody chooses

    public void Choose(MovieChoices choices)
    {
        if (choices == Choices) return;
        Choices = choices;
        Reconsider();
    }

    public void Choose(MovieFormat format) => Choose(Choices.In(format, Whole.Width));

    /// <param name="sound">Its number.</param>
    /// <param name="percent">From 0 to 150.</param>
    public void SetVolume(int sound, double percent)
    {
        var volume = Math.Abs(percent - 100) < Near ? 1 : Math.Clamp(Math.Round(percent) / 100, 0, 1.5);
        if (_volumes[sound] == volume) return;
        _volumes[sound] = volume;
        Reconsider();
    }

    /// <summary>Somebody knows now how the movie was written. That is no change.</summary>
    public void Recognize(MovieFormat original)
    {
        if (Choices.Format == _original) Choices = Choices with { Format = original };
        _original = original;
        Reconsider();
    }

    /// <summary>A setting has another value, and the look may depend on it.</summary>
    public void Follow(string setting)
    {
        var isAboutLooks = setting == Key.RecordScale.Name
            || (setting.StartsWith("style.", StringComparison.Ordinal) && setting != Key.Presets.Name);
        if (isAboutLooks && Look is not null) Reconsider();
    }

    // The part to keep

    /// <summary>The playhead goes there, as far as the movie does.</summary>
    public void Go(double second)
    {
        var time = Math.Clamp(double.IsFinite(second) ? second : 0, 0, Seconds);
        if (time == Time) return;
        Time = time;
        Moved?.Invoke();
    }

    /// <summary>The same within the part that stays.</summary>
    public void GoWithin(double second) => Go(Math.Clamp(second, Start, End));

    public void SetStart(double second)
    {
        Start = Math.Clamp(second, 0, Math.Max(End - Shortest, 0));
        Go(Start);
        Reconsider();
    }

    public void SetEnd(double second)
    {
        End = Math.Clamp(second, Math.Min(Start + Shortest, Seconds), Seconds);
        Go(End);
        Reconsider();
    }

    public void KeepEverything()
    {
        (Start, End) = (0, Seconds);
        Reconsider();
    }

    // Cropping

    public void BeginCropping()
    {
        if (Phase != MoviePhase.Ready || IsMaking || Cropping is not null || Choices.Format.IsSound() || About is not { } about) return;
        Cropping = new CropModel(Area, about.Width, about.Height);
        Cropping.Changed += () => Changed?.Invoke();
        Changed?.Invoke();
    }

    /// <param name="applies">False leaves everything as it was.</param>
    public void EndCropping(bool applies)
    {
        if (Cropping is not { } crop) return;
        Cropping = null;
        if (applies) Choices = Choices with { Crop = crop.IsWhole ? null : crop.Area };
        Reconsider();
    }
}
