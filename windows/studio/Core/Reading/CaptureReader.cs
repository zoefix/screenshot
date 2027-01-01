namespace Screenshot.Studio.Reading;

/// <summary>Finds out what is written in captures.</summary>
public interface ICaptureReader
{
    /// <summary>The text belongs to whoever asks for it. Goes on with something else when nobody waits any more.</summary>
    /// <exception cref="Bridging.BridgeException">There is no such capture, or nobody could read it.</exception>
    Task<PictureWords> Read(string id, CancellationToken token);
}

/// <summary>Has them read by the same program that reads for the one that stays open.</summary>
/// <param name="root">The folder of the history.</param>
/// <param name="program">The path of the program.</param>
public sealed class CaptureReader(string root, string program) : ICaptureReader
{
    public Task<PictureWords> Read(string id, CancellationToken token) =>
        Task.Run(() => PictureWords.Read(root, id, program, token), token);
}
