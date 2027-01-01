namespace Screenshot.Studio.Movies;

/// <summary>Opens the movie, finds out how large something of it would be, and makes it.</summary>
public sealed partial class MovieModel
{
    /// <summary>As many as the bar has room for, each as large as it is there on the sharpest screens.</summary>
    private static readonly StripSize s_strip = new(14, 240, 160);

    private CancellationTokenSource _opening = new();
    private CancellationTokenSource? _estimating;
    private CancellationTokenSource? _making;

    /// <summary>
    /// How long nothing has to change until it is measured how large the result is going to be. Whoever drags a handle would have to wait
    /// for that otherwise.
    /// </summary>
    public TimeSpan Rest { get; init; }

    /// <summary>Why the movie cannot be opened.</summary>
    public MovieProblem Problem { get; private set; }

    /// <summary>About how many bytes the result is going to have. Null as long as nobody knows.</summary>
    public long? Estimate { get; private set; }

    /// <summary>The movie does not get as small as somebody wants it.</summary>
    public bool IsLimitTooLow { get; private set; }

    /// <summary>From 0 to 1 while something is being made, and null otherwise.</summary>
    public double? Progress { get; private set; }

    public bool IsMaking => Progress is not null;

    /// <summary>Everything that is known about the movie is there at once, and its small pictures come a little later.</summary>
    public async Task Open()
    {
        var token = _opening.Token;
        try
        {
            var (about, _) = await worker.Open(Movie, default, token);
            token.ThrowIfCancellationRequested();
            _volumes = [.. about.Sounds.Select(_ => 1.0)];
            (About, End, Phase) = (about, about.Seconds, MoviePhase.Ready);
            Reconsider();
            var (_, strip) = await worker.Open(Movie, s_strip, token);
            token.ThrowIfCancellationRequested();
            Strip = strip;
            Changed?.Invoke();
        }
        catch (Exception) when (token.IsCancellationRequested)
        {
            // Nobody waits for it any more.
        }
        catch (Exception error)
        {
            note(error);
            // Without small pictures everything else still works.
            if (Phase == MoviePhase.Ready) return;
            (Phase, Problem) = (MoviePhase.Failed, (error as MovieException)?.Problem ?? MovieProblem.Other);
            Changed?.Invoke();
        }
    }

    /// <summary>Makes what somebody has chosen, next to the movie.</summary>
    /// <param name="discard">
    /// Puts the movie where people find again what they have deleted, so that the result takes its place. If it stays after all, the result
    /// gets the next name that is free. Null keeps both from the beginning.
    /// </param>
    /// <returns>
    /// Where the result is. That is the movie itself when nothing is to be changed, and null when somebody has changed their mind.
    /// </returns>
    /// <exception cref="MovieException">Nothing has become of it.</exception>
    /// <exception cref="IOException">The same, because of the folder that it was meant for.</exception>
    public async Task<string?> Make(Func<string, Task>? discard = null)
    {
        if (Phase != MoviePhase.Ready || IsMaking) return null;
        if (IsUnchanged) return Movie;
        _estimating?.Cancel();
        var token = (_making = new CancellationTokenSource()).Token;
        var (source, job) = (Movie, Job);
        string? workshop = null;
        Progress = 0;
        Changed?.Invoke();
        try
        {
            workshop = await Task.Run(() => MovieFiles.MakeWorkshop(source), token);
            var made = Path.Combine(workshop, MovieFiles.NameOf(source) + "." + job.Format.Extension());
            await worker.Export(source, made, job, fileOf(job.Look?.Backdrop), new Progress<double>(Tell), token);
            token.ThrowIfCancellationRequested();
            // Nobody can stop it from here on, because the movie may be gone already.
            if (discard is not null) await discard(source);
            return await MovieFiles.Place(made, source);
        }
        catch (OperationCanceledException)
        {
            return null;
        }
        finally
        {
            if (workshop is not null) await Task.Run(() => MovieFiles.CloseWorkshop(workshop));
            (Progress, _making) = (null, null);
            // Somebody may not have waited long enough to hear how large it is going to be.
            if (Estimate is null && !IsLimitTooLow) Reconsider();
            else Changed?.Invoke();
        }

        void Tell(double share)
        {
            // What comes after the end is about something that is over.
            if (token.IsCancellationRequested || _making?.Token != token) return;
            Progress = share;
            Changed?.Invoke();
        }
    }

    /// <summary>Whatever is being made is not wanted any more.</summary>
    public void Cancel() => _making?.Cancel();

    /// <summary>Begins anew, with the file that has taken the place of the movie.</summary>
    public Task Reopen(string movie)
    {
        _opening.Cancel();
        _estimating?.Cancel();
        _opening = new CancellationTokenSource();
        (Movie, Phase, About, Strip) = (movie, MoviePhase.Loading, null, MovieStrip.None);
        (Choices, Cropping, _original) = (new MovieChoices(), null, default);
        _volumes = [];
        (Start, End, Estimate, IsLimitTooLow) = (0, 0, null, false);
        Go(0);
        Changed?.Invoke();
        return Open();
    }

    /// <summary>Nobody needs the movie any more. What is being made of it goes as well.</summary>
    public void Close()
    {
        _opening.Cancel();
        _estimating?.Cancel();
        _making?.Cancel();
        worker.Dispose();
    }

    /// <summary>Something about the result is different, so it has another size.</summary>
    private void Reconsider()
    {
        _estimating?.Cancel();
        _estimating = null;
        (Estimate, IsLimitTooLow) = (IsUnchanged ? About?.Bytes : null, false);
        Changed?.Invoke();
        if (Phase == MoviePhase.Ready && !IsUnchanged && !IsMaking && !_opening.IsCancellationRequested) Measure();
    }

    private async void Measure()
    {
        var token = (_estimating = new CancellationTokenSource()).Token;
        try
        {
            await Task.Delay(Rest, token);
            var job = Job;
            var bytes = await worker.Estimate(Movie, job, fileOf(job.Look?.Backdrop), token);
            if (token.IsCancellationRequested) return;
            Estimate = bytes;
        }
        catch (Exception) when (token.IsCancellationRequested)
        {
            return;
        }
        catch (Exception error)
        {
            IsLimitTooLow = error is MovieException { Smallest: not null };
            if (!IsLimitTooLow) note(error);
        }
        Changed?.Invoke();
    }
}
