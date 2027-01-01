using Screenshot.Studio.Messages;

namespace Screenshot.Studio.History;

/// <summary>
/// Finished images in files, which the other program makes: for a close look, and for other programs. Those need a file before somebody
/// drags it, because hardly any of them takes the promise of one. What nobody has taken goes again.
/// </summary>
/// <param name="delete">Gets a file that nobody needs any more.</param>
public sealed class FinishedFiles(CaptureJobs jobs, Action<string> delete)
{
    /// <summary>Whoever goes back and forth does not have to wait each time, but each of them may have some megabytes.</summary>
    private const int Most = 24;

    /// <summary>The one that was made last comes last.</summary>
    private readonly List<(string Id, int Version, string File)> _files = [];

    /// <summary>Goes up when everything looks different from now on.</summary>
    private int _edition;

    /// <summary>The file with a finished image, or null when there is none.</summary>
    /// <param name="version">Another one stands for other pixels under the same identifier.</param>
    public async Task<string?> Get(string id, int version, CancellationToken token = default)
    {
        if (Find(id, version) is { } known) return known;
        var edition = _edition;
        var result = await jobs.Run([id], CaptureAction.Export, token);
        if (result.Files is not [var file]) return null;
        // Somebody has changed the look while it was being made. It still has to do for this time.
        if (edition == _edition) _files.Add((id, version, file));
        while (_files.Count > Most) Drop(0);
        return file;
    }

    /// <summary>Another program has these files now, or is going to read them in a moment. The other program of ours deletes them later.</summary>
    public void GiveAway(IEnumerable<string> files)
    {
        var gone = files.ToHashSet();
        _files.RemoveAll(one => gone.Contains(one.File));
    }

    /// <summary>Everything looks different from now on, or the window closes.</summary>
    public void Clear()
    {
        _edition++;
        while (_files.Count > 0) Drop(_files.Count - 1);
    }

    private string? Find(string id, int version) =>
        _files.FindIndex(one => one.Id == id && one.Version == version) is >= 0 and var index ? _files[index].File : null;

    private void Drop(int index)
    {
        var file = _files[index].File;
        _files.RemoveAt(index);
        delete(file);
    }
}
