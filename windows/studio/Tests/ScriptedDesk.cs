using Screenshot.Studio.Messages;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Tests;

/// <summary>Plays the program that stays open, with keys that are only in memory.</summary>
/// <param name="check">What comes of an attempt to reach a service.</param>
internal sealed class ScriptedDesk(Func<ModelAccess, ModelCheck> check) : IKeyDesk
{
    public ScriptedDesk()
        : this(_ => new ModelCheck(Models, null, null, null))
    {
    }

    /// <summary>Two models, of which the second one is small and fast.</summary>
    public static IReadOnlyList<ModelChoice> Models { get; } =
        [Named("large"), new("small-flash", "Small", new ModelTraits(true, ["off", "low"], []))];

    public List<(KeyAction Action, ModelAccess Access)> Orders { get; } = [];

    /// <summary>By the computer that they are for, and the program on it.</summary>
    public Dictionary<string, string> Keys { get; } = [];

    /// <summary>Whether Windows keeps what it is told to, and deletes what it is told to.</summary>
    public (bool Keeps, bool Forgets) Obeys { get; init; } = (true, true);

    /// <summary>The services take their time until somebody lets them go on.</summary>
    public TaskCompletionSource? Pause { get; set; }

    public static ModelChoice Named(string id) => new(id, id, ModelTraits.Unknown);

    public static ModelCheck Failed(ProblemKind kind) => new([], new ModelProblem(kind), null, null);

    public async Task<KeyAnswer?> Ask(KeyAction action, ModelAccess access, CancellationToken token)
    {
        if (action == KeyAction.Check && Pause is { } pause) await pause.Task.WaitAsync(token);
        Orders.Add((action, access));
        var place = Uri.TryCreate(access.Endpoint, UriKind.Absolute, out var address) ? address.Authority : "";
        if (action == KeyAction.Keep && Obeys.Keeps) Keys[place] = access.Key;
        if (action == KeyAction.Forget && Obeys.Forgets) Keys.Remove(place);
        return new KeyAnswer(Keys.ContainsKey(place), action == KeyAction.Check ? check(access) : null);
    }
}
