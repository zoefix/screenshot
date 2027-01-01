using System.Text.Json;

namespace Screenshot.Studio.Movies;

/// <summary>A microphone or a camera.</summary>
/// <param name="Id">What the settings remember of it.</param>
/// <param name="Name">What Windows calls it.</param>
public sealed record NamedDevice(string Id, string Name);

/// <summary>What is connected to this computer, as the program that records sees it.</summary>
public sealed record RecordingDevices(IReadOnlyList<NamedDevice> Microphones, IReadOnlyList<NamedDevice> Cameras)
{
    /// <summary>Nobody has more of them.</summary>
    private const int Most = 64;

    public static RecordingDevices None { get; } = new([], []);

    /// <param name="line">What the program has printed.</param>
    public static RecordingDevices Read(string line)
    {
        try
        {
            using var document = JsonDocument.Parse(line);
            return new RecordingDevices(List(document.RootElement, "microphones"), List(document.RootElement, "cameras"));
        }
        // There is still the one that Windows prefers.
        catch (Exception error) when (error is JsonException or KeyNotFoundException or InvalidOperationException)
        {
            return None;
        }
    }

    /// <summary>What there is to choose from. One that is chosen but not connected right now stays, or nobody would see that.</summary>
    /// <param name="chosen">The identifier of one of them, or nothing for the one that Windows prefers.</param>
    /// <param name="usual">What people call that one.</param>
    /// <param name="missing">What people read instead of the name of one that is not connected.</param>
    public static IReadOnlyList<NamedDevice> Offered(
        IReadOnlyList<NamedDevice> connected, string chosen, string usual, string missing)
    {
        var offered = connected.Prepend(new NamedDevice("", usual)).ToList();
        if (offered.All(device => device.Id != chosen)) offered.Add(new NamedDevice(chosen, missing));
        return offered;
    }

    private static List<NamedDevice> List(JsonElement devices, string name) =>
    [
        .. devices.GetProperty(name).EnumerateArray()
            .Select(device => new NamedDevice(device.GetProperty("id").GetString() ?? "", device.GetProperty("name").GetString() ?? ""))
            .Where(device => device is { Id.Length: > 0, Name.Length: > 0 })
            .Take(Most),
    ];
}
