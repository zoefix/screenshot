using System.Diagnostics;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;

namespace Screenshot.Studio.Pictures;

/// <summary>
/// Shows every window in every state, takes a picture of it from the screen, and looks for texts that do not fit and controls without a
/// name.
/// </summary>
/// <param name="only">Pictures with one of these in their names. Parts with a plus sign between them have to be there together.</param>
internal sealed class Photographer(string folder, IReadOnlyList<string> only)
{
    /// <summary>Something is wrong with the screen if it takes that long, such as that nobody is logged in.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMinutes(14);

    /// <summary>Until the first window has everything that it reads from files.</summary>
    private static readonly TimeSpan s_warmUp = TimeSpan.FromMilliseconds(500);

    /// <summary>Frames until something that glides has arrived.</summary>
    private const int MostFrames = 60;

    /// <summary>Until every file was read, and every capture is open that somebody is going to draw on.</summary>
    private const int MostWaits = 300;

    /// <summary>Before something counts as a problem.</summary>
    private const int MostLooks = 8;

    /// <summary>Of a page. None is that long, but something may be wrong with it.</summary>
    private const int MostParts = 9;

    private const string Dark = "dark";

    /// <summary>Each of them takes some megabytes until it is written.</summary>
    private readonly SemaphoreSlim _desks = new(Math.Max(Environment.ProcessorCount, 2));
    private readonly List<Task> _writing = [];
    private readonly SortedSet<string> _problems = [];
    private int _count;

    /// <summary>What it is doing, for when it never comes to an end.</summary>
    private volatile string _step = "the beginning";

    /// <summary>False when something is wrong with one of the windows.</summary>
    public async Task<bool> TakeAll()
    {
        var clock = Stopwatch.StartNew();
        using var guard = new Timer(_ => GiveUp(), null, s_patience, Timeout.InfiniteTimeSpan);
        folder = Path.GetFullPath(folder);
        Directory.CreateDirectory(folder);
        Motion.HoldStill();
        // Nothing lights up below the pointer there.
        Win32.SetCursorPos(0, 0);
        var samples = Path.Combine(folder, "samples");
        var resident = new PretendResident(samples);
        foreach (var kind in Shots.All.GroupBy(shot => (shot.Window, shot.HasNoCaptures)))
        {
            resident.HasCaptures = !kind.Key.HasNoCaptures;
            if (kind.Any(shot => Variants(shot).Any())) await TakeWindow(kind.Key.Window, [.. kind], resident);
        }
        await Task.WhenAll(_writing);
        await Remove(samples);

        string[] report = [.. _problems, $"{_count} pictures in {clock.Elapsed.TotalSeconds:0} s, {_problems.Count} problems"];
        File.WriteAllLines(Path.Combine(folder, "report.txt"), report);
        // Always UTF-8, whatever a console would like to have.
        using (var output = new StreamWriter(Console.OpenStandardOutput()))
        {
            foreach (var line in report) output.WriteLine(line);
        }
        return _problems.Count == 0 && _count > 0;
    }

    /// <summary>The last window may still be tidying up in there.</summary>
    private static async Task Remove(string folder)
    {
        for (var tries = 1; Directory.Exists(folder); tries++)
        {
            try
            {
                Directory.Delete(folder, recursive: true);
            }
            catch (IOException) when (tries < 20)
            {
                await Task.Delay(50);
            }
        }
    }

    private async Task TakeWindow(WindowKind kind, IReadOnlyList<Shot> shots, PretendResident resident)
    {
        using var subject = new Subject(kind, resident);
        var frame = subject.Frame;
        if (frame.Window.AppWindow.Presenter is OverlappedPresenter presenter) presenter.IsAlwaysOnTop = true;
        frame.ComeToFront();
        await Task.Delay(s_warmUp);
        // The window keeps its size and its language as long as it can, because everything is made anew for another one.
        var all = shots.SelectMany(shot => Variants(shot).Select(variant => (Shot: shot, Variant: variant)));
        Variant? before = null;
        foreach (var (shot, variant) in all.OrderBy(one => one.Variant.Order))
        {
            _step = $"{variant.NameOf(shot)}, being arranged";
            if (variant.Size != before?.Size) frame.Resize(SizeOf(variant.Size, frame));
            frame.Root.RequestedTheme = variant.Theme == Dark ? ElementTheme.Dark : ElementTheme.Light;
            (SampleMovie.Fate, SampleModels.Fate) = (shot.Fate, shot.Models);
            subject.Begin(variant.Language, [.. shot.Changes]);
            // Windows take up another language a moment later.
            if (variant.Language != before?.Language) await Frames.Next();
            before = variant;
            await Frames.Quiet(MostWaits);
            shot.Arrange(subject);
            if (shot.Then is { } then)
            {
                await Frames.Quiet(MostWaits);
                then(subject);
            }
            _step = $"{variant.NameOf(shot)}, being taken";
            await Take(shot, variant, subject);
        }
    }

    private async Task Take(Shot shot, Variant variant, Subject subject)
    {
        var (frame, name) = (subject.Frame, variant.NameOf(shot));
        Write(await Settle(frame, shot.IsRestless), name);
        // Everything is in the same place in the dark.
        if (variant.Theme != Dark)
        {
            foreach (var problem in await Inspected(frame)) _problems.Add($"{name}: {problem}");
        }
        if (shot.IsCovered || shot.Window != WindowKind.Settings) return;

        // The rest of a page that is longer than the window.
        var scroller = subject.Settings.Page!.Scroller;
        for (var number = 2; number <= MostParts && scroller.VerticalOffset < scroller.ScrollableHeight - 1; number++)
        {
            // A little of what was there before shows how it goes on.
            var next = Math.Min(scroller.VerticalOffset + Math.Max(scroller.ViewportHeight - 60, 60), scroller.ScrollableHeight);
            scroller.ChangeView(null, next, null, disableAnimation: true);
            scroller.UpdateLayout();
            Write(await Settle(frame, shot.IsRestless), $"{name}-{number}");
        }
    }

    /// <summary>What is wrong with a window for good. One that is still arranging itself looks wrong for a moment as well.</summary>
    private static async Task<IReadOnlyList<string>> Inspected(WindowFrame frame)
    {
        for (var tries = 1; ; tries++)
        {
            string[] problems = [.. Inspector.Inspect(frame.Root)];
            if (problems.Length == 0 || tries == MostLooks) return problems;
            await Task.Delay(100);
            frame.Root.UpdateLayout();
        }
    }

    /// <summary>What the window looks like as soon as nothing in it changes any more.</summary>
    private static async Task<Capture> Settle(WindowFrame frame, bool isRestless)
    {
        frame.Root.UpdateLayout();
        await Frames.Next();
        var last = Capture.Of(frame.Handle);
        for (var count = 0; count < (isRestless ? 1 : MostFrames); count++)
        {
            await Frames.Next();
            var now = Capture.Of(frame.Handle);
            if (now.IsSame(last) && !PictureLoader.IsBusy) return now;
            last = now;
        }
        return last;
    }

    /// <summary>Somebody else makes a file of it, while the next one is being arranged.</summary>
    private void Write(Capture capture, string name)
    {
        _count++;
        _desks.Wait();
        _writing.Add(Task.Run(() =>
        {
            try
            {
                File.WriteAllBytes(Path.Combine(folder, $"{name}.png"), capture.ToPng());
            }
            finally
            {
                _desks.Release();
            }
        }));
    }

    private void GiveUp()
    {
        Console.Out.WriteLine($"stopped after {s_patience.TotalMinutes:0} minutes and {_count} pictures, at {_step}");
        Environment.Exit(1);
    }

    // Which pictures there are

    /// <summary>Those of a shot that somebody wants.</summary>
    private IEnumerable<Variant> Variants(Shot shot) =>
        Variant.All.Where(variant => variant.IsPartOf(shot.Coverage) && IsWanted(variant.NameOf(shot)));

    private bool IsWanted(string name) => only.Count == 0 || only.Any(words => words.Split('+').All(name.Contains));

    private static SizeInt32 SizeOf(string size, WindowFrame frame) => size switch
    {
        "narrow" => new SizeInt32(frame.Least.Width, frame.Size.Height),
        "small" => frame.Least,
        _ => frame.Size,
    };

    /// <param name="Order">What takes long to change comes as rarely as possible.</param>
    private sealed record Variant(string Size, string Theme, string Language, int Order)
    {
        public static IReadOnlyList<Variant> All { get; } =
            [.. Every().Select((one, index) => new Variant(one.Size, one.Theme, one.Language, index))];

        public string NameOf(Shot shot) => $"{shot.Name}-{Size}-{Theme}-{Language}";

        public bool IsPartOf(Coverage coverage)
        {
            var (isRoomy, isUsual) = (Size == "normal", Language == Languages.TraditionalChinese);
            return coverage switch
            {
                Coverage.Languages => isRoomy,
                Coverage.Sizes => isUsual,
                Coverage.Colors => isRoomy && isUsual,
                Coverage.Single => isRoomy && isUsual && Theme != Dark,
                _ => true,
            };
        }

        private static IEnumerable<(string Size, string Theme, string Language)> Every()
        {
            foreach (var size in new[] { "normal", "narrow" })
            {
                foreach (var language in Languages.All) yield return (size, "light", language);
            }
            // The colors have nothing to do with the language or the size.
            yield return ("normal", Dark, Languages.TraditionalChinese);
            // As small as it gets, which is about the layout and not about the texts.
            yield return ("small", "light", Languages.TraditionalChinese);
        }
    }
}
