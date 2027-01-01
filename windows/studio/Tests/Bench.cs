using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Tests;

/// <summary>Settings without another program, and everything that they would have told it.</summary>
internal sealed class Bench
{
    public Bench() => Preferences = new PreferenceModel(Sent.Add, time => Alarm = time, Clock);

    public Clock Clock { get; } = new();

    public List<FromStudio> Sent { get; } = [];

    /// <summary>When the settings want to be called again.</summary>
    public TimeSpan? Alarm { get; private set; }

    public PreferenceModel Preferences { get; }

    /// <summary>What was asked for since the last time.</summary>
    public IReadOnlyList<FromStudio> Take()
    {
        FromStudio[] sent = [.. Sent];
        Sent.Clear();
        return sent;
    }

    /// <summary>The other program says that a setting has this value.</summary>
    public void Confirm(Setting setting, object? value) => Preferences.Confirm(new Dictionary<string, object?> { [setting.Name] = value });
}
