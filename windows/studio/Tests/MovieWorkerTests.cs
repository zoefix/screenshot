using System.Collections.Concurrent;
using System.IO.Pipes;
using System.Text;
using System.Text.Json;
using Screenshot.Studio.Movies;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class MovieWorkerTests : IDisposable
{
    private const string About =
        """{"type":"about","movie":{"seconds":2.5,"width":64,"height":32,"rate":30,"bytes":9,"sounds":["system"]},"strip":[2,1,1]}""";

    private readonly List<PretendedProgram> _started = [];
    private readonly MovieWorker _worker;

    /// <summary>What the program answers to a request of this type. Nothing ends the program.</summary>
    private Func<string, PretendedProgram, byte[]?> _answer = (_, _) => null;

    public MovieWorkerTests() => _worker = new MovieWorker(() =>
    {
        var program = new PretendedProgram((type, self) => _answer(type, self));
        _started.Add(program);
        return program;
    });

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    public void Dispose() => _worker.Dispose();

    private static byte[] Line(string json) => Encoding.UTF8.GetBytes(json + "\n");

    [Fact]
    public async Task The_pictures_come_behind_the_numbers()
    {
        // Two pixels, one of which looks like the end of a line.
        _answer = (_, _) => [.. Line(About), 10, 10, 10, 10, 1, 2, 3, 4];
        var (about, strip) = await _worker.Open("a.mp4", new StripSize(14, 240, 160), Token);
        Assert.Equal((2.5, 64, 32), (about.Seconds, about.Width, about.Height));
        Assert.Equal((2, 1, 1), (strip.Count, strip.Width, strip.Height));
        Check.Same<byte>([1, 2, 3, 4], strip.Picture(1).ToArray());
        // The next one is understood as well, so nothing was left behind.
        _answer = (_, _) => Line("""{"type":"estimated","bytes":77}""");
        Assert.Equal(77, await _worker.Estimate("a.mp4", new MovieJob(), null, Token));
        Assert.Single(_started);
    }

    [Fact]
    public async Task Nobody_gets_more_pictures_than_asked_for()
    {
        _answer = (_, _) => Line(About);
        await Assert.ThrowsAsync<MovieException>(() => _worker.Open("a.mp4", default, Token));
    }

    [Fact]
    public async Task Says_how_far_it_has_come_and_what_went_wrong()
    {
        var steps = new Steps();
        _answer = (_, _) => Line("""
            {"type":"progress","share":0.5}
            {"type":"progress","share":0.75}
            {"type":"done","bytes":5,"width":2,"height":2,"seconds":1}
            """);
        await _worker.Export("a.mp4", "b.mp4", new MovieJob(), null, steps, Token);
        Check.Same([0.5, 0.75], steps.All);
        _answer = (_, _) => Line("""{"type":"failed","problem":{"kind":"other","detail":"x"},"smallest":12}""");
        var error = await Assert.ThrowsAsync<MovieException>(() => _worker.Export("a", "b", new MovieJob(), null, steps, Token));
        Assert.Equal(MovieProblem.Other, error.Problem);
        Assert.Equal(12, error.Smallest);
    }

    [Fact]
    public async Task Whatever_is_being_made_can_be_stopped()
    {
        using var stop = new CancellationTokenSource();
        // It goes on until somebody says that they do not want it any more.
        _answer = (type, program) => type == "cancel" ? Line("""{"type":"failed","problem":{"kind":"nothing"},"smallest":null}""") : [];
        var making = _worker.Export("a", "b", new MovieJob(), null, new Steps(), stop.Token);
        var next = _worker.Estimate("a", new MovieJob(), null, Token);
        while (_started.Count == 0 || _started[0].Heard.IsEmpty) await Task.Delay(1, Token);
        // The second one has to wait for its turn.
        Assert.Single(_started[0].Heard);
        stop.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => making);
        _answer = (_, _) => Line("""{"type":"estimated","bytes":3}""");
        while (!_started[0].Heard.Contains("estimate")) await Task.Delay(1, Token);
        _started[0].Say("""{"type":"estimated","bytes":3}""");
        Assert.Equal(3, await next);
    }

    [Fact]
    public async Task A_program_that_has_ended_is_started_again()
    {
        _answer = (_, _) => null;
        await Assert.ThrowsAsync<MovieException>(() => _worker.Estimate("a", new MovieJob(), null, Token));
        _answer = (_, _) => Line("""{"type":"estimated","bytes":3}""");
        Assert.Equal(3, await _worker.Estimate("a", new MovieJob(), null, Token));
        Assert.Equal(2, _started.Count);
    }

    [Fact]
    public async Task Nothing_is_left_of_a_window_that_has_closed()
    {
        _answer = (_, _) => [];
        var estimate = _worker.Estimate("a", new MovieJob(), null, Token);
        while (_started.Count == 0 || _started[0].Heard.IsEmpty) await Task.Delay(1, Token);
        _worker.Dispose();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => estimate);
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => _worker.Estimate("a", new MovieJob(), null, Token));
        Assert.Single(_started);
    }

    /// <summary>Hears about it on the thread that says so.</summary>
    private sealed class Steps : IProgress<double>
    {
        public List<double> All { get; } = [];

        public void Report(double value) => All.Add(value);
    }

    /// <summary>Two pipes with somebody at the other end.</summary>
    private sealed class PretendedProgram : IExportProgram
    {
        private readonly AnonymousPipeServerStream _requests = new(PipeDirection.Out);
        private readonly AnonymousPipeServerStream _answers = new(PipeDirection.In);
        private readonly AnonymousPipeClientStream _mouth;

        public PretendedProgram(Func<string, PretendedProgram, byte[]?> answer)
        {
            _mouth = new AnonymousPipeClientStream(PipeDirection.Out, _answers.ClientSafePipeHandle);
            var ear = new AnonymousPipeClientStream(PipeDirection.In, _requests.ClientSafePipeHandle);
            new Thread(() =>
            {
                using var reader = new StreamReader(ear);
                while (reader.ReadLine() is { } line)
                {
                    var type = JsonDocument.Parse(line).RootElement.GetProperty("type").GetString()!;
                    Heard.Enqueue(type);
                    if (answer(type, this) is not { } said) break;
                    _mouth.Write(said);
                }
                _mouth.Dispose();
            })
            {
                IsBackground = true,
            }.Start();
        }

        public ConcurrentQueue<string> Heard { get; } = [];

        public Stream Requests => _requests;

        public Stream Answers => _answers;

        public void Say(string json) => _mouth.Write(Line(json));

        public void Dispose() => _requests.Dispose();
    }
}
