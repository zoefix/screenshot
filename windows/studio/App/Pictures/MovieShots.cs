using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Pictures;

/// <summary>Every state of the window in which people cut a movie.</summary>
internal static class MovieShots
{
    public static IReadOnlyList<Shot> All { get; } =
    [
        Of("open", Coverage.Everything, _ => { }),
        Of("cut", Coverage.Sizes, window =>
        {
            window.Model.SetStart(3.1);
            window.Model.SetEnd(9.6);
            window.Model.Go(6.3);
        }),
        // Where there is little room the side lies over the movie then, and otherwise it goes.
        Of("side", Coverage.Everything, window => window.TogglePane()),
        Of("backdrop", Coverage.Languages, window => Choose(window, choices => choices with { Style = OutputStyle.Backdrop })) with
        {
            Changes = [(Key.Ratio, "3:2"), (Key.Watermark, "github.com/zoefix")],
        },
        Of("picture", Coverage.Colors, window =>
        {
            Choose(window, choices => choices with { Style = OutputStyle.Backdrop });
            window.Side!.ShowEnd();
        }) with
        {
            Changes = [(Key.Backdrop, "picture")],
        },
        Of("transparent", Coverage.Colors, window =>
        {
            window.Model.Choose(MovieFormat.Webp);
            Choose(window, choices => choices with { Style = OutputStyle.Transparent });
        }),
        Of("animation", Coverage.Languages, window => window.Model.Choose(MovieFormat.Gif)),
        Of("sound", Coverage.Languages, window => window.Model.Choose(MovieFormat.M4a)),
        Of("limit", Coverage.Languages, window => Choose(window, choices => choices with { Limit = MovieChoices.Limits[1] })) with
        {
            Fate = MovieFate.TooLarge,
        },
        Of("cropping", Coverage.Everything, window =>
        {
            window.Perform(MovieAction.Crop);
            window.Model.Cropping!.Choose("four-three");
        }),
        Of("cropped", Coverage.Single, window =>
        {
            window.Model.BeginCropping();
            window.Model.Cropping!.Choose("square");
            window.Model.EndCropping(applies: true);
        }),
        Of("making", Coverage.Languages, window =>
        {
            window.Model.SetEnd(8);
            window.Perform(MovieAction.Save);
            Wait(window.Model);
        }),
        Of("saved", Coverage.Colors, window => window.Status.Tell(Texts.Of("editor.saved", "Videos"), "\uE73E", [SampleMovie.Place])),
        Of("complaint", Coverage.Languages, window => window.Complain(new MovieException(MovieProblem.DiskFull))),
        Of("unplayable", Coverage.Languages, _ => { }) with { Fate = MovieFate.Unplayable },
        Of("failed", Coverage.Languages, _ => { }) with { Fate = MovieFate.Broken },
        Of("waiting", Coverage.Colors, window => window.ShowWaiting()) with { Fate = MovieFate.Slow, IsRestless = true },
    ];

    private static Shot Of(string name, Coverage coverage, Action<MovieWindow> arrange) =>
        new($"movie-{name}", WindowKind.Movie, subject => arrange(subject.Movie)) { Coverage = coverage };

    private static void Choose(MovieWindow window, Func<MovieChoices, MovieChoices> change) =>
        window.Model.Choose(change(window.Model.Choices));

    /// <summary>It takes a moment until something has come of it.</summary>
    private static async void Wait(MovieModel model)
    {
        using var busy = PictureLoader.Expect();
        while (model.Progress == 0) await Task.Delay(1);
    }
}
