namespace Screenshot.Studio.Preferences;

/// <summary>A setting without its type, for whoever deals with all of them. Raw values are those of the messages.</summary>
public abstract class Setting(string name, bool isPublic)
{
    public string Name => name;

    /// <summary>Whether the user changes it. All others belong to the program that stays open.</summary>
    public bool IsPublic => isPublic;

    /// <summary>What the app comes with.</summary>
    public abstract object? RawStandard { get; }

    /// <summary>The nearest value that this setting can have.</summary>
    internal abstract object? Tidy(object? raw);
}

/// <summary>A setting whose value has this type.</summary>
public sealed class Setting<T> : Setting
{
    private readonly Func<object?, T> _read;
    private readonly Func<T, object?> _write;

    internal Setting(string name, T standard, Func<object?, T> read, Func<T, object?> write, bool isPublic = true)
        : base(name, isPublic)
    {
        Standard = standard;
        _read = read;
        _write = write;
    }

    public T Standard { get; }

    public override object? RawStandard => _write(Standard);

    public T Read(object? raw) => _read(raw);

    public object? Write(T value) => _write(value);

    internal override object? Tidy(object? raw) => _write(_read(raw));
}
