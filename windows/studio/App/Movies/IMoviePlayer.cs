using Microsoft.UI.Xaml;
using Screenshot.Studio.Desktop;

namespace Screenshot.Studio.Movies;

/// <summary>Plays a movie, and shows the picture at any place of it. Everything happens on the thread of the window.</summary>
internal interface IMoviePlayer : IDisposable
{
    /// <summary>Gets how the movie was written, if that is known. Its picture is there from now on.</summary>
    event Action<MovieFormat?>? Opened;

    /// <summary>Nothing on this computer can play it.</summary>
    event Action? Failed;

    /// <summary>It has played until the end of the file.</summary>
    event Action? Ended;

    /// <summary>The picture, which fills whatever room it gets.</summary>
    FrameworkElement Surface { get; }

    /// <summary>Where it is, in seconds.</summary>
    double Time { get; }

    void Open(string movie);

    /// <summary>Lets go of the file.</summary>
    void Close();

    /// <param name="speed">2 is twice as fast.</param>
    void Play(double speed);

    void Pause();

    /// <summary>Shows the picture at another place, in seconds.</summary>
    void Go(double second);

    /// <param name="sound">Its number. There is only one at a time, and none at all when this is null.</param>
    /// <param name="volume">From 0 to 1.</param>
    void Hear(int? sound, double volume);
}

/// <summary>Whom the windows ask about movies and devices. When the program takes pictures of itself, these are others.</summary>
/// <param name="Rest">How long nothing has to change until somebody finds out how large the result is going to be.</param>
internal sealed record MovieTools(
    Func<IMovieWorker> Worker, Func<IMoviePlayer> Player, Func<Task<RecordingDevices>> Devices, Func<Consent, bool> IsDenied, TimeSpan Rest)
{
    public static MovieTools Usual { get; } = new(
        () => new MovieWorker(RecorderProgram.Start), () => new MoviePlayer(), RecorderProgram.Devices, consent => consent.IsDenied,
        TimeSpan.FromMilliseconds(450));
}
