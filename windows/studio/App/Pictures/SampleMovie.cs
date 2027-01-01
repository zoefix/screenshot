using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Movies;

namespace Screenshot.Studio.Pictures;

/// <summary>What happens to the movie in a picture.</summary>
internal enum MovieFate
{
    Usual,

    /// <summary>Nothing can play it, but the other program can open it.</summary>
    Unplayable,

    /// <summary>It does not get as small as somebody wants it.</summary>
    TooLarge,

    /// <summary>Nobody can open it.</summary>
    Broken,

    /// <summary>It never opens.</summary>
    Slow,

    /// <summary>Windows does not let anybody use the microphone and the camera.</summary>
    Refused,
}

/// <summary>A movie that somebody could have recorded. There is no file of it: everything is drawn, and nothing plays.</summary>
internal static class SampleMovie
{
    private const int Width = 1920;
    private const int Height = 1080;
    private const double Seconds = 12.4;
    private const long Bytes = 18_400_000;

    /// <summary>In points. So large is what somebody has recorded.</summary>
    private const double Wide = 960;

    private static readonly Action<Sketch, double, double>[] s_scenes =
        [SampleScenes.Code, SampleScenes.Page(0x3B6CF6), SampleScenes.Chat];

    private static readonly RecordingDevices s_devices = new(
        [new NamedDevice("{1}", "Headset"), new NamedDevice("{2}", "USB Microphone")], [new NamedDevice("{3}", "HD Webcam")]);

    /// <summary>The same for every window.</summary>
    private static MovieStrip? s_strip;

    /// <summary>Nobody has to wait for anything.</summary>
    public static MovieTools Tools { get; } = new(
        () => new Worker(), () => new Player(), () => Task.FromResult(s_devices), _ => Fate == MovieFate.Refused, TimeSpan.Zero);

    /// <summary>Where the file would be.</summary>
    public static string Place { get; private set; } = "";

    public static MovieFate Fate { get; set; }

    /// <param name="folder">The one for recordings. Something that is being made needs a place.</param>
    public static void Settle(string folder) => Place = Path.Combine(Directory.CreateDirectory(folder).FullName, "Recording.mp4");

    /// <param name="share">Of the movie, from 0 to 1. Something else is on the screen after each third of it.</param>
    private static Sketch Draw(double share, int width, int height)
    {
        var sketch = new Sketch(width, height, width / Wide);
        s_scenes[Math.Min((int)(share * s_scenes.Length), s_scenes.Length - 1)](sketch, Wide, Wide * height / width);
        return sketch;
    }

    private sealed class Worker : IMovieWorker
    {
        public async Task<(MovieAbout About, MovieStrip Strip)> Open(string source, StripSize strip, CancellationToken token)
        {
            if (Fate == MovieFate.Slow) await Task.Delay(Timeout.Infinite, token);
            if (Fate == MovieFate.Broken) throw new MovieException(MovieProblem.Other);
            var about = new MovieAbout(Seconds, Width, Height, 60, Bytes, [MovieSound.System, MovieSound.Microphone]);
            return (about, strip.Count == 0 ? MovieStrip.None : (s_strip ??= Pictures(strip)));
        }

        private static MovieStrip Pictures(StripSize wanted)
        {
            var size = wanted with { Height = wanted.Width * Height / Width };
            var pixels = Enumerable.Range(0, size.Count)
                .SelectMany(index => Draw((index + 0.5) / size.Count, size.Width, size.Height).Pixels);
            return new MovieStrip(size, [.. pixels]);
        }

        /// <summary>It never ends, or nobody could take a picture of it.</summary>
        public async Task Export(
            string source, string target, MovieJob job, string? picture, IProgress<double> progress, CancellationToken token)
        {
            progress.Report(0.42);
            await Task.Delay(Timeout.Infinite, token);
        }

        public Task<long> Estimate(string source, MovieJob job, string? picture, CancellationToken token)
        {
            if (Fate == MovieFate.TooLarge) return Task.FromException<long>(new MovieException(MovieProblem.Other, Bytes));
            var part = ((job.End ?? Seconds) - (job.Start ?? 0)) / Seconds;
            return Task.FromResult((long)(Bytes * part * (job.Width ?? Width) / Width));
        }

        public void Dispose()
        {
        }
    }

    /// <summary>Shows a single picture all the time.</summary>
    private sealed class Player : IMoviePlayer
    {
        private readonly Image _picture = new() { Stretch = Stretch.Fill };

        public Player()
        {
            AutomationProperties.SetAccessibilityView(_picture, AccessibilityView.Raw);
            _picture.Source = Bitmaps.Of(Draw(0.5, Width, Height).Pixels, Width, Height);
        }

        public event Action<MovieFormat?>? Opened;

        public event Action? Failed;

        /// <summary>Nothing ever ends here.</summary>
        public event Action? Ended
        {
            add { }
            remove { }
        }

        public FrameworkElement Surface => _picture;

        public double Time { get; private set; }

        public void Open(string movie)
        {
            if (Fate == MovieFate.Unplayable) Failed?.Invoke();
            else Opened?.Invoke(MovieFormat.H264);
        }

        public void Close()
        {
        }

        public void Dispose()
        {
        }

        public void Play(double speed)
        {
        }

        public void Pause()
        {
        }

        public void Go(double second) => Time = second;

        public void Hear(int? sound, double volume)
        {
        }
    }
}
