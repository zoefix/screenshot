namespace Screenshot.Studio.History;

/// <summary>
/// Which captures are selected, which of them has the keyboard, and what clicks and keys do to that, as in the File Explorer. Places are
/// numbers in the order of the window.
/// </summary>
public sealed class CaptureSelection
{
    private readonly HashSet<string> _chosen = [];
    private IReadOnlyList<string> _all = [];
    private Dictionary<string, int> _places = [];

    /// <summary>Where a range begins.</summary>
    private string? _anchor;

    /// <summary>What was selected before somebody has begun to draw a frame.</summary>
    private HashSet<string>? _before;

    /// <summary>The captures that are selected have changed, or the one with the keyboard.</summary>
    public event Action? Changed;

    public int Count => _chosen.Count;

    /// <summary>The place of the one with the keyboard. Null when there is none.</summary>
    public int? Current { get; private set; }

    public string? CurrentId => Current is { } place ? _all[place] : null;

    public bool Contains(string id) => _chosen.Contains(id);

    /// <summary>The selected ones in the order of the window.</summary>
    public IEnumerable<string> Ids => _all.Where(_chosen.Contains);

    public int? PlaceOf(string id) => _places.TryGetValue(id, out var place) ? place : null;

    /// <summary>Other captures are shown. What cannot be seen any more must not be deleted by accident.</summary>
    public void Follow(IReadOnlyList<string> all)
    {
        var current = CurrentId;
        (_all, _before) = (all, null);
        _places = new Dictionary<string, int>(all.Count);
        for (var place = 0; place < all.Count; place++) _places[all[place]] = place;
        Current = current is null ? null : PlaceOf(current);
        if (_anchor is not null && !_places.ContainsKey(_anchor)) _anchor = null;
        _chosen.RemoveWhere(id => !_places.ContainsKey(id));
        Changed?.Invoke();
    }

    // The mouse

    /// <summary>
    /// A button goes down on a capture. One that is selected already stays so with all others until the button goes up, because somebody may
    /// want to drag them.
    /// </summary>
    /// <returns>Whether <see cref="Release"/> still has something to do.</returns>
    public bool Press(int place, bool adds, bool extends)
    {
        if (!adds && !extends && _chosen.Contains(_all[place]))
        {
            Move(place);
            return true;
        }
        Go(place, adds, extends, toggles: true);
        return false;
    }

    /// <summary>The button goes up where it went down, and nothing was dragged.</summary>
    public void Release(int place) => Go(place, adds: false, extends: false, toggles: false);

    /// <summary>A menu opens for a capture. It is about all that are selected if that is one of them.</summary>
    public void Point(int place)
    {
        if (_chosen.Contains(_all[place])) Move(place);
        else Go(place, adds: false, extends: false, toggles: false);
    }

    /// <summary>Somebody draws a frame around captures.</summary>
    /// <param name="adds">Those that are selected already stay so.</param>
    public void Frame(IEnumerable<int> places, bool adds)
    {
        _before ??= adds ? new HashSet<string>(_chosen) : [];
        HashSet<string> framed = [.. _before, .. places.Select(place => _all[place])];
        if (framed.SetEquals(_chosen)) return;
        _chosen.Clear();
        _chosen.UnionWith(framed);
        Changed?.Invoke();
    }

    /// <summary>The frame is complete.</summary>
    public void EndFrame() => _before = null;

    // The keyboard

    /// <summary>An arrow key leads to another capture.</summary>
    /// <param name="onlyMoves">The selection stays as it is, and only the keyboard goes there.</param>
    public void Walk(int place, bool onlyMoves, bool extends)
    {
        if (onlyMoves && !extends) Move(place);
        else Go(place, adds: onlyMoves, extends, toggles: false);
    }

    /// <summary>Selects the one with the keyboard as well, or not any more.</summary>
    public void Toggle()
    {
        if (Current is { } place) Go(place, adds: true, extends: false, toggles: true);
    }

    // Everything else

    public void All()
    {
        _chosen.UnionWith(_all);
        if (Current is null && _all.Count > 0) Current = 0;
        Changed?.Invoke();
    }

    public void None()
    {
        if (_chosen.Count == 0) return;
        _chosen.Clear();
        Changed?.Invoke();
    }

    /// <summary>This one and no other. Nothing happens when it is not shown.</summary>
    public void Only(string id)
    {
        if (PlaceOf(id) is { } place) Go(place, adds: false, extends: false, toggles: false);
    }

    private void Move(int place)
    {
        if (Current == place) return;
        Current = place;
        Changed?.Invoke();
    }

    private void Go(int place, bool adds, bool extends, bool toggles)
    {
        var id = _all[place];
        Current = place;
        if (extends)
        {
            var anchor = _anchor is not null && PlaceOf(_anchor) is { } known ? known : place;
            _anchor ??= id;
            if (!adds) _chosen.Clear();
            for (var one = Math.Min(anchor, place); one <= Math.Max(anchor, place); one++) _chosen.Add(_all[one]);
        }
        else
        {
            _anchor = id;
            if (!adds) _chosen.Clear();
            if (!_chosen.Add(id) && toggles) _chosen.Remove(id);
        }
        Changed?.Invoke();
    }
}
