namespace Screenshot.Studio.Movies;

/// <summary>A program that takes requests and answers them. It ends when nobody needs it any more.</summary>
public interface IExportProgram : IDisposable
{
    Stream Requests { get; }

    Stream Answers { get; }
}

/// <summary>
/// Lets the program that records do the work. It is started for the first request, and stays for the next ones, because getting everything
/// ready takes longer than most requests. One comes after the other, since each of them may need the whole graphics card. So whatever is
/// cancelled is either the one that is being worked on, or has never been asked for.
/// </summary>
/// <param name="start">Starts the program. Any thread may do that.</param>
public sealed class MovieWorker(Func<IExportProgram> start) : IMovieWorker
{
    private readonly SemaphoreSlim _turns = new(1);
    private readonly Lock _door = new();
    private Conversation? _conversation;
    private bool _isClosed;

    public async Task<(MovieAbout About, MovieStrip Strip)> Open(string source, StripSize strip, CancellationToken token)
    {
        var (answer, pixels) = await Ask(new ToExport.Open(source, strip), null, token);
        return answer is FromExport.About about
            ? (about.Movie, about.Strip.Count > 0 ? new MovieStrip(about.Strip, pixels) : MovieStrip.None)
            : throw new MovieException(MovieProblem.Other);
    }

    public async Task Export(
        string source, string target, MovieJob job, string? picture, IProgress<double> progress, CancellationToken token)
    {
        var (answer, _) = await Ask(new ToExport.Export(source, target, job, picture), progress, token);
        if (answer is not FromExport.Done) throw new MovieException(MovieProblem.Other);
    }

    public async Task<long> Estimate(string source, MovieJob job, string? picture, CancellationToken token)
    {
        var (answer, _) = await Ask(new ToExport.Estimate(source, job, picture), null, token);
        return answer is FromExport.Estimated estimated ? estimated.Bytes : throw new MovieException(MovieProblem.Other);
    }

    /// <summary>Whatever is being made is not wanted any more.</summary>
    public void Dispose()
    {
        lock (_door)
        {
            _isClosed = true;
            End();
        }
    }

    private async Task<(FromExport Answer, byte[] Pixels)> Ask(ToExport request, IProgress<double>? progress, CancellationToken token)
    {
        await _turns.WaitAsync(token);
        try
        {
            // It has to end before the next one begins, also when nobody waits for it any more.
            return await Task.Run(() => Talk(request, progress, token), CancellationToken.None);
        }
        finally
        {
            _turns.Release();
        }
    }

    private (FromExport Answer, byte[] Pixels) Talk(ToExport request, IProgress<double>? progress, CancellationToken token)
    {
        token.ThrowIfCancellationRequested();
        var conversation = Begin();
        conversation.Say(request);
        (FromExport Answer, byte[] Pixels) heard;
        // Whoever cancels does not wait here, and the answer to that comes like any other.
        using (token.Register(() => conversation.Say(new ToExport.Cancel())))
        {
            while (true)
            {
                if (conversation.Hear(request) is not { } next)
                {
                    lock (_door)
                    {
                        if (_conversation == conversation) End();
                        // Somebody has closed it in the middle of a sentence.
                        if (_isClosed) throw new OperationCanceledException();
                    }
                    throw new MovieException(MovieProblem.Other);
                }
                heard = next;
                if (heard.Answer is not FromExport.Progress step) break;
                progress?.Report(step.Share);
            }
        }
        token.ThrowIfCancellationRequested();
        return heard.Answer is FromExport.Failed failed ? throw new MovieException(failed.Problem, failed.Smallest) : heard;
    }

    private Conversation Begin()
    {
        lock (_door)
        {
            if (_isClosed) throw new OperationCanceledException();
            return _conversation ??= new Conversation(start());
        }
    }

    /// <summary>The next request begins with a new program.</summary>
    private void End()
    {
        _conversation?.Dispose();
        _conversation = null;
    }

    private sealed class Conversation(IExportProgram program) : IDisposable
    {
        private readonly LineReader _answers = new(program.Answers);
        private readonly Lock _mouth = new();

        /// <summary>A program that does not listen does not answer either, and that is noticed soon enough.</summary>
        public void Say(ToExport message)
        {
            try
            {
                lock (_mouth)
                {
                    program.Requests.Write(ExportWriter.Write(message));
                    program.Requests.Flush();
                }
            }
            catch (Exception error) when (error is IOException or ObjectDisposedException or InvalidOperationException)
            {
                // See above.
            }
        }

        /// <summary>The next answer, with the pixels behind it. Null when nothing that makes sense is going to come any more.</summary>
        public (FromExport Answer, byte[] Pixels)? Hear(ToExport request)
        {
            try
            {
                if (_answers.Line() is not { } line || ExportReader.Read(line) is not { } answer) return null;
                if (answer is not FromExport.About { Strip: var strip }) return (answer, Array.Empty<byte>());
                // Nobody gets more than what was asked for.
                var isWanted = request is ToExport.Open { Strip: var wanted }
                    && strip.Count >= 0 && strip.Width >= 0 && strip.Height >= 0
                    && strip.Count <= wanted.Count && strip.Width <= wanted.Width && strip.Height <= wanted.Height;
                if (!isWanted) return null;
                return _answers.Bytes(checked(strip.Count * strip.Width * strip.Height * 4)) is { } pixels ? (answer, pixels) : null;
            }
            catch (Exception error) when (error is IOException or ObjectDisposedException or InvalidOperationException)
            {
                return null;
            }
        }

        public void Dispose() => program.Dispose();
    }
}
