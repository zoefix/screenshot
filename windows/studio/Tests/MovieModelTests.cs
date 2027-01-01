using Screenshot.Studio.Looks;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class MovieModelTests : IDisposable
{
    private readonly string _folder = Directory.CreateTempSubdirectory("screenshot-movie-").FullName;
    private readonly Bench _bench = new();
    private readonly PretendedWorker _worker = new();
    private readonly List<Exception> _noted = [];
    private readonly MovieModel _model;

    public MovieModelTests()
    {
        var movie = Path.Combine(_folder, "Recording.mp4");
        File.WriteAllText(movie, "original");
        _model = new MovieModel(movie, _worker, _bench.Preferences, FileOf, _noted.Add)
        {
            Rest = TimeSpan.FromMilliseconds(1), Density = 2,
        };
    }

    public void Dispose()
    {
        _model.Close();
        Directory.Delete(_folder, recursive: true);
    }

    private IEnumerable<string?> Files =>
        Directory.EnumerateFileSystemEntries(_folder).Select(Path.GetFileName).Order(StringComparer.Ordinal);

    private static string? FileOf(Backdrop? backdrop) => backdrop is Backdrop.Wallpaper ? "wall.jpg" : null;

    /// <summary>Waits until everybody knows how large it is going to be.</summary>
    private async Task Settle()
    {
        while (_model.Estimate is null && !_model.IsLimitTooLow) await Task.Delay(1, TestContext.Current.CancellationToken);
    }

    // Opening

    [Fact]
    public void Begins_with_all_of_it_as_it_is() => OneThread.Run(async () =>
    {
        Assert.Equal(MoviePhase.Loading, _model.Phase);
        await _model.Open();
        Assert.Equal(MoviePhase.Ready, _model.Phase);
        Assert.True(_model is { IsWhole: true, IsUnchanged: true, HasSound: true, Estimate: PretendedWorker.Bytes });
        Assert.Equal((0.0, 20.0, 20.0), (_model.Start, _model.End, _model.Length));
        Assert.Equal(14, _model.Strip.Count);
        // There is nothing to find out about a file that is there already.
        Assert.Empty(_worker.Estimated);
    });

    [Fact]
    public void Says_why_it_does_not_open() => OneThread.Run(async () =>
    {
        _worker.Trouble = new MovieException(MovieProblem.NoMedia);
        await _model.Open();
        Assert.Equal((MoviePhase.Failed, MovieProblem.NoMedia), (_model.Phase, _model.Problem));
        Assert.Single(_noted);
    });

    [Fact]
    public void Knowing_how_it_was_written_changes_nothing() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.Recognize(MovieFormat.Hevc);
        Assert.Equal(MovieFormat.Hevc, _model.Choices.Format);
        Assert.True(_model.IsUnchanged);
        // Somebody has chosen something else before.
        _model.Choose(MovieFormat.Gif);
        _model.Recognize(MovieFormat.H264);
        Assert.Equal(MovieFormat.Gif, _model.Choices.Format);
    });

    // Cutting

    [Fact]
    public void Something_always_stays() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.SetStart(5);
        Assert.Equal((5.0, 5.0), (_model.Start, _model.Time));
        _model.SetEnd(1);
        Assert.Equal(5 + MovieModel.Shortest, _model.End, 9);
        _model.SetStart(99);
        Assert.Equal(5, _model.Start, 9);
        _model.SetEnd(99);
        _model.SetStart(-3);
        Assert.True(_model.IsWhole);
        _model.SetStart(8);
        _model.SetEnd(12);
        _model.Choose(_model.Choices with { Speed = 2 });
        Assert.Equal(2, _model.Length);
        Assert.Equal(8, _model.Job.Start);
        Assert.Equal(12, _model.Job.End);
        _model.KeepEverything();
        Assert.Null(_model.Job.Start);
        Assert.Null(_model.Job.End);
    });

    [Fact]
    public void The_playhead_stays_in_the_movie() => OneThread.Run(async () =>
    {
        await _model.Open();
        var moved = 0;
        _model.Moved += () => moved++;
        _model.Go(7);
        _model.Go(7);
        _model.Go(double.NaN);
        _model.Go(1000);
        Assert.Equal((20.0, 3), (_model.Time, moved));
        _model.SetEnd(10);
        _model.GoWithin(15);
        Assert.Equal(10, _model.Time);
        // A recording of a screen on which hardly anything happens.
        Assert.Equal(1 / 30.0, _model.Step);
    });

    // What becomes of it

    [Fact]
    public void An_animation_is_slower_and_not_too_wide() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.Choose(_model.Choices with { Limit = 10_000_000 });
        _model.Choose(MovieFormat.Gif);
        Assert.Equal((15, 0.5, null), (_model.Choices.Rate, _model.Choices.Share, _model.Choices.Limit));
        Assert.Equal((960, 540), _model.SizeAt(0.5));
        Assert.Equal(960, _model.Job.Width);
        _model.Choose(_model.Choices with { Quality = 0.3 });
        // Back to a movie, for which the quality does not count.
        _model.Choose(MovieFormat.H264);
        Assert.True(_model.IsUnchanged);
    });

    [Fact]
    public void Round_corners_need_a_backdrop_where_nobody_can_see_through()
    {
        var clear = new MovieChoices { Format = MovieFormat.Webp, Style = OutputStyle.Transparent };
        Assert.Equal(OutputStyle.Backdrop, clear.In(MovieFormat.H264, 800).Style);
        Assert.Equal(OutputStyle.Backdrop, clear.In(MovieFormat.Gif, 800).Style);
        Assert.Equal(OutputStyle.Transparent, clear.In(MovieFormat.Apng, 800).Style);
        // A sound has no look, and it may become a picture again.
        Assert.Equal(OutputStyle.Transparent, clear.In(MovieFormat.Wav, 800).Style);
        Assert.Equal(1, new MovieChoices().In(MovieFormat.Gif, 1200).Share);
        foreach (var format in MovieFormats.Names.All)
        {
            Assert.Contains(new MovieChoices().In(format, 4000).Rate, MovieChoices.Rates(format));
            Assert.Contains(clear.In(format, 4000).Style, MovieChoices.Styles(format).Append(clear.Style));
        }
        Assert.DoesNotContain(MovieFormat.M4a, MovieChoices.Formats(hasSound: false));
        Assert.Contains(MovieFormat.M4a, MovieChoices.Formats(hasSound: true));
    }

    [Fact]
    public void The_look_comes_from_the_settings() => OneThread.Run(async () =>
    {
        await _model.Open();
        Assert.Null(_model.Job.Look);
        Assert.Equal(1, _model.Job.Scale);
        _model.Choose(_model.Choices with { Style = OutputStyle.Backdrop });
        Assert.Equal((2.0, 56.0), (_model.Job.Scale, _model.Job.Look!.Room.Left));
        // 56 points on each side, each of which has two pixels.
        Assert.Equal((1920 + 224, 1080 + 224), _model.SizeAt(1));
        await Settle();
        _bench.Confirm(Key.Backdrop, "wallpaper");
        _model.Follow(Key.Backdrop.Name);
        Assert.Null(_model.Estimate);
        await Settle();
        Check.Same([null, "wall.jpg"], _worker.Estimated.Select(one => one.Picture));
        _bench.Confirm(Key.RecordScale, "single");
        _model.Follow(Key.RecordScale.Name);
        Assert.Equal((1920 + 112, 1080 + 112), _model.SizeAt(1));
        // Only the sound is left, so there is nothing around it.
        _model.Choose(MovieFormat.M4a);
        Assert.Null(_model.Job.Look);
        // And nothing that could be in the settings about it makes a difference.
        await Settle();
        _model.Follow(Key.CornerRadius.Name);
        Assert.NotNull(_model.Estimate);
    });

    [Fact]
    public void Full_volume_is_easy_to_find() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.SetVolume(0, 40);
        Check.Same([0.4, 1], _model.Job.Volumes);
        _model.SetVolume(0, 97);
        Assert.Empty(_model.Job.Volumes);
        _model.SetVolume(1, 500);
        Check.Same([1, 1.5], _model.Job.Volumes);
        Assert.False(_model.IsUnchanged);
    });

    // Cropping

    [Fact]
    public void Cropping_counts_only_when_somebody_says_so() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.BeginCropping();
        _model.Cropping!.Choose("square");
        _model.EndCropping(applies: false);
        Assert.True(_model.IsUnchanged);
        _model.BeginCropping();
        _model.Cropping!.Choose("square");
        _model.EndCropping(applies: true);
        Assert.Equal(new PixelArea(420, 0, 1080, 1080), _model.Job.Crop);
        Assert.Equal((1080, 1080), _model.SizeAt(1));
        // It goes on where it has ended.
        _model.BeginCropping();
        Assert.Equal(_model.Job.Crop, _model.Cropping!.Area);
        _model.Cropping.Reset();
        _model.EndCropping(applies: true);
        Assert.Null(_model.Job.Crop);
        _model.Choose(MovieFormat.Wav);
        _model.BeginCropping();
        Assert.Null(_model.Cropping);
    });

    // How large it gets

    [Fact]
    public void Only_the_last_choice_is_measured() => OneThread.Run(async () =>
    {
        await _model.Open();
        for (var second = 1; second < 5; second++) _model.SetStart(second);
        Assert.Null(_model.Estimate);
        await Settle();
        Assert.Equal(4, Assert.Single(_worker.Estimated).Job.Start);
        Assert.Equal(PretendedWorker.Guess, _model.Estimate);
        _model.KeepEverything();
        Assert.Equal(PretendedWorker.Bytes, _model.Estimate);
    });

    [Fact]
    public void Says_when_it_cannot_get_that_small() => OneThread.Run(async () =>
    {
        await _model.Open();
        _worker.Trouble = new MovieException(MovieProblem.Other, 12);
        _model.Choose(_model.Choices with { Limit = 10_000_000 });
        await Settle();
        Assert.True(_model.IsLimitTooLow);
        Assert.Empty(_noted);
        _worker.Trouble = null;
        _model.Choose(_model.Choices with { Limit = null });
        Assert.False(_model.IsLimitTooLow);
    });

    // Making it

    [Fact]
    public void A_new_file_gets_a_name_that_is_free() => OneThread.Run(async () =>
    {
        await _model.Open();
        // There is nothing to do.
        Assert.Equal(_model.Movie, await _model.Make());
        Assert.Empty(_worker.Made);
        _model.SetEnd(10);
        List<double?> told = [];
        _model.Changed += () => told.Add(_model.Progress);
        Assert.Equal(Path.Combine(_folder, "Recording 2.mp4"), await _model.Make());
        Assert.Contains(0.0, told);
        Assert.Null(_model.Progress);
        _model.Choose(MovieFormat.Apng);
        Assert.Equal(Path.Combine(_folder, "Recording.png"), await _model.Make());
        // The folder in which they were made is gone.
        Check.Same(["Recording 2.mp4", "Recording.mp4", "Recording.png"], Files);
        Assert.Equal("original", File.ReadAllText(_model.Movie));
    });

    [Fact]
    public void The_result_takes_the_place_of_the_movie() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.SetEnd(10);
        var result = await _model.Make(movie =>
        {
            File.Delete(movie);
            return Task.CompletedTask;
        });
        Assert.Equal(_model.Movie, result);
        Check.Same(["Recording.mp4"], Files);
        Assert.Equal("made", File.ReadAllText(result!));
        await _model.Reopen(result!);
        Assert.True(_model is { Phase: MoviePhase.Ready, IsUnchanged: true });
    });

    [Fact]
    public void Nothing_is_lost_when_the_movie_has_to_stay() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.SetEnd(10);
        Assert.Equal(Path.Combine(_folder, "Recording 2.mp4"), await _model.Make(_ => Task.CompletedTask));
        Assert.Equal("original", File.ReadAllText(_model.Movie));
    });

    [Fact]
    public void Nothing_is_left_when_somebody_changes_their_mind_or_when_it_fails() => OneThread.Run(async () =>
    {
        await _model.Open();
        _model.SetEnd(10);
        _worker.TakesForever = true;
        var making = _model.Make();
        Assert.True(_model.IsMaking);
        // One after the other.
        Assert.Null(await _model.Make());
        while (_worker.Made.Count == 0) await Task.Delay(1, TestContext.Current.CancellationToken);
        _model.Cancel();
        Assert.Null(await making);
        _worker.TakesForever = false;
        _worker.Trouble = new MovieException(MovieProblem.DiskFull);
        var error = await Assert.ThrowsAsync<MovieException>(() => _model.Make());
        Assert.Equal(MovieProblem.DiskFull, error.Problem);
        Check.Same(["Recording.mp4"], Files);
        Assert.False(_model.IsMaking);
    });

    /// <summary>Knows a movie of twenty seconds with two sounds, and makes files with a single word in them.</summary>
    private sealed class PretendedWorker : IMovieWorker
    {
        public const long Bytes = 5_000_000;
        public const long Guess = 1_234_567;

        public Exception? Trouble { get; set; }

        public bool TakesForever { get; set; }

        public List<(MovieJob Job, string? Picture)> Estimated { get; } = [];

        public List<string> Made { get; } = [];

        public Task<(MovieAbout About, MovieStrip Strip)> Open(string source, StripSize strip, CancellationToken token)
        {
            if (Trouble is { } trouble) return Task.FromException<(MovieAbout, MovieStrip)>(trouble);
            var about = new MovieAbout(20, 1920, 1080, 2.5, Bytes, [MovieSound.System, MovieSound.Microphone]);
            return Task.FromResult((about, new MovieStrip(strip, new byte[strip.Count * strip.Width * strip.Height * 4])));
        }

        public async Task Export(
            string source, string target, MovieJob job, string? picture, IProgress<double> progress, CancellationToken token)
        {
            Made.Add(target);
            if (TakesForever) await Task.Delay(Timeout.Infinite, token);
            if (Trouble is { } trouble) throw trouble;
            await File.WriteAllTextAsync(target, "made", token);
        }

        public Task<long> Estimate(string source, MovieJob job, string? picture, CancellationToken token)
        {
            if (Trouble is { } trouble) return Task.FromException<long>(trouble);
            Estimated.Add((job, picture));
            return Task.FromResult(Guess);
        }

        public void Dispose()
        {
        }
    }
}
