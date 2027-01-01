using Screenshot.Studio.Bridging;
using Screenshot.Studio.Reading;

namespace Screenshot.Studio.Editor;

/// <summary>
/// The text of the image that somebody works on. It can be selected as long as nobody draws, types or crops. What is covered has no text,
/// so with every change the old text goes, and it is read again when somebody asks for it. Belongs to the thread of the window.
/// </summary>
public sealed class EditorText
{
    /// <summary>Nobody draws a single line for long.</summary>
    private static readonly TimeSpan s_pause = TimeSpan.FromMilliseconds(40);

    private readonly EditorModel _model;
    private readonly Func<CancellationToken, Task<PictureWords>> _read;
    private readonly long _first;
    private long _version;
    private bool _isClosed;

    /// <param name="read">Reads what is in the files.</param>
    public EditorText(EditorModel model, Func<CancellationToken, Task<PictureWords>> read)
    {
        (_model, _read) = (model, read);
        _first = _version = model.State.Version;
        model.Changed += Follow;
    }

    public PictureReader Reader { get; } = new();

    /// <summary>Somebody can select something of it. Otherwise the pointer is only about the marks.</summary>
    public bool IsWithinReach => !_isClosed && _model.State is { Tool: null, Typing: null, Crop: null } && !_model.IsPicking;

    /// <summary>
    /// Whoever looks at the image for a moment may want to have something of its text. Once it has been changed, that waits until somebody
    /// asks.
    /// </summary>
    public bool IsWorthReading => IsWithinReach && _version == _first && Reader is { Words: null, IsReading: false };

    /// <summary>Somebody waits for what is private to be found.</summary>
    public bool IsSearching { get; private set; }

    /// <summary>Nobody needs the text any more.</summary>
    public void Close()
    {
        if (_isClosed) return;
        _isClosed = true;
        _model.Changed -= Follow;
        Reader.Reset();
    }

    /// <summary>Reads the image as it is now, unless that was done already.</summary>
    public Task<ReadOutcome> Read() => Reader.Read(async token =>
    {
        // Whoever reads it only knows what is in the files, and what was covered last has to be in there.
        if (!await _model.Keep()) throw new BridgeException("failed");
        token.ThrowIfCancellationRequested();
        return await _read(token);
    });

    /// <summary>Lights the text up and copies all of it, or gives the image its light back.</summary>
    /// <param name="copy">Tells whether that has worked.</param>
    /// <returns>The key of what to say about it. Null when there is nothing to say.</returns>
    public async Task<string?> Light(Func<string, Task<bool>> copy)
    {
        // Nobody knows yet what is going to be left.
        if (_model.IsCropping) return null;
        if (Reader.IsLit)
        {
            Reader.IsLit = false;
            return null;
        }
        _model.PutAway();
        Reader.IsLit = true;
        var outcome = await Read();
        // Somebody draws by now, or does not want to know any more.
        if (outcome == ReadOutcome.Stopped || !Reader.IsLit) return null;
        if (outcome == ReadOutcome.Found && Reader.Words is { } words)
        {
            return await copy(words.Everything) ? "read.copied" : "studio.problem.unknown";
        }
        Reader.IsLit = false;
        return outcome == ReadOutcome.Failed ? "read.failed" : "read.nothing";
    }

    /// <summary>Covers whatever looks like an address, a number or a key, in one step.</summary>
    /// <returns>How many places that were. Null when something is not covered that should be, or when nobody waits any more.</returns>
    public async Task<int?> CoverSecrets()
    {
        IsSearching = true;
        try
        {
            while (!_isClosed)
            {
                var outcome = await Read();
                if (outcome == ReadOutcome.Failed) return null;
                // With every change the places may be others, and then it begins anew.
                if (outcome == ReadOutcome.Stopped || Reader.Words is not { } words) continue;
                if (_model.IsPressed)
                {
                    await Task.Delay(s_pause);
                    continue;
                }
                var places = words.Secrets();
                if (places.Count == 0) return 0;
                _model.Ask(EditorRequest.Cover(places));
                // Nobody may believe that there was nothing, only because there is no room for more marks.
                return _model.State.Covered is > 0 and var count ? count : null;
            }
            return null;
        }
        finally
        {
            IsSearching = false;
        }
    }

    private void Follow()
    {
        if (_model.State.Version != _version)
        {
            _version = _model.State.Version;
            Reader.Reset();
        }
        else if (!IsWithinReach)
        {
            Reader.IsLit = false;
        }
    }
}
