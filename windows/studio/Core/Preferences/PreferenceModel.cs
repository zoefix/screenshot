using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Preferences;

/// <summary>
/// The settings as the windows show them. What the user changes shows at once, but only what the other program sends back counts,
/// because nobody else writes the file.
/// </summary>
/// <param name="send">Hands a message to the other program.</param>
/// <param name="wake">Asks for a call of <see cref="Tick"/> after this time, which replaces what was asked for before.</param>
public sealed class PreferenceModel(Action<FromStudio> send, Action<TimeSpan> wake, TimeProvider time)
{
    /// <summary>While somebody drags a slider, its setting goes out no more often than this.</summary>
    public static readonly TimeSpan Pace = TimeSpan.FromMilliseconds(30);

    /// <summary>A change that nobody has confirmed after this time was refused.</summary>
    public static readonly TimeSpan Patience = TimeSpan.FromSeconds(2);

    private readonly Dictionary<string, object?> _confirmed = [];
    private readonly Dictionary<string, Change> _changes = [];

    /// <summary>What a setting shows now is different, whoever did it. Gets its name.</summary>
    public event Action<string>? Changed;

    public T Get<T>(Setting<T> setting) => setting.Read(Shown(setting));

    public void Set<T>(Setting<T> setting, T value)
    {
        var raw = setting.Write(value);
        // Nothing means what the app came with, so there has to be another way to say that there is no hot key.
        var wire = raw is null && setting.RawStandard is not null ? HotKey.None : raw;
        Take(setting, raw, wire);
    }

    /// <summary>Back to what the app came with.</summary>
    public void Reset(Setting setting) => Take(setting, setting.RawStandard, null);

    public bool IsStandard(Setting setting) => Equals(Shown(setting), setting.RawStandard);

    /// <summary>What a setting shows, as the messages have it.</summary>
    public object? Raw(Setting setting) => Shown(setting);

    /// <summary>What the other program says about all settings.</summary>
    public void Confirm(IReadOnlyDictionary<string, object?> values)
    {
        List<string> different = [];
        foreach (var setting in Key.All)
        {
            if (!values.TryGetValue(setting.Name, out var raw)) continue;
            var before = Shown(setting);
            _confirmed[setting.Name] = setting.Tidy(raw);
            // An answer to an earlier change must not move a slider back that is still being dragged.
            if (_changes.TryGetValue(setting.Name, out var change) && !change.IsWaiting && Equals(change.Shown, _confirmed[setting.Name]))
            {
                _changes.Remove(setting.Name);
            }
            if (!Equals(before, Shown(setting))) different.Add(setting.Name);
        }
        foreach (var name in different) Changed?.Invoke(name);
    }

    /// <summary>Sends what still waits, before anything else is said or the program ends.</summary>
    public void Flush()
    {
        foreach (var (name, change) in _changes)
        {
            if (change.IsWaiting) Send(name, change);
        }
        Wake();
    }

    public void Tick()
    {
        List<string> refused = [];
        foreach (var (name, change) in _changes)
        {
            var elapsed = time.GetElapsedTime(change.Sent);
            if (change.IsWaiting && elapsed >= Pace) Send(name, change);
            else if (!change.IsWaiting && elapsed >= Patience) refused.Add(name);
        }
        foreach (var name in refused) _changes.Remove(name);
        foreach (var name in refused) Changed?.Invoke(name);
        Wake();
    }

    private object? Shown(Setting setting) =>
        _changes.TryGetValue(setting.Name, out var change) ? change.Shown : _confirmed.GetValueOrDefault(setting.Name, setting.RawStandard);

    private void Take(Setting setting, object? raw, object? wire)
    {
        if (Equals(Shown(setting), raw)) return;
        if (_changes.TryGetValue(setting.Name, out var change))
        {
            (change.Shown, change.Wire, change.IsWaiting) = (raw, wire, true);
            if (time.GetElapsedTime(change.Sent) >= Pace) Send(setting.Name, change);
        }
        else
        {
            _changes[setting.Name] = change = new Change { Shown = raw, Wire = wire };
            Send(setting.Name, change);
        }
        Wake();
        Changed?.Invoke(setting.Name);
    }

    private void Send(string name, Change change)
    {
        (change.IsWaiting, change.Sent) = (false, time.GetTimestamp());
        send(new FromStudio.Change(name, change.Wire));
    }

    private void Wake()
    {
        if (_changes.Count == 0) return;
        var next = _changes.Values.Min(change => (change.IsWaiting ? Pace : Patience) - time.GetElapsedTime(change.Sent));
        wake(next > TimeSpan.Zero ? next : TimeSpan.Zero);
    }

    /// <summary>What the user wants and the other program has not confirmed yet.</summary>
    private sealed class Change
    {
        public object? Shown { get; set; }

        /// <summary>What goes out for it.</summary>
        public object? Wire { get; set; }

        public bool IsWaiting { get; set; }

        /// <summary>When the last one went out.</summary>
        public long Sent { get; set; }
    }
}
