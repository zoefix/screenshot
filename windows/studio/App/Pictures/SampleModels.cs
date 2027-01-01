using Screenshot.Studio.Messages;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Pictures;

/// <summary>What happens to somebody who connects a service.</summary>
internal enum ModelFate
{
    /// <summary>There is no key yet, and the first one that somebody types is the right one.</summary>
    New,

    /// <summary>There is a key already.</summary>
    Kept,

    /// <summary>The service does not accept any key.</summary>
    Refused,

    /// <summary>Nobody answers.</summary>
    Unreachable,

    /// <summary>It answers, and has no models.</summary>
    Empty,

    /// <summary>It never comes to an end.</summary>
    Slow,
}

/// <summary>Services and assistants that somebody could have. Nobody is asked anything.</summary>
internal static class SampleModels
{
    private static readonly string[] s_efforts = ["off", "low", "medium", "high"];

    public static ModelFate Fate { get; set; }

    /// <summary>The names are made up. One of them is as long as they get.</summary>
    public static IReadOnlyList<ModelChoice> All { get; } =
    [
        Model("aurora-3-flash", "Aurora 3 Flash", sees: true, s_efforts),
        Model("aurora-3-pro", "Aurora 3 Pro", sees: true, s_efforts),
        Model("aurora-3-pro-preview-2026-12-01-long-context", "Aurora 3 Pro Preview (December 2026, long context)", sees: true, s_efforts),
        Model("aurora-2-mini", "Aurora 2 mini", sees: false, s_efforts),
        Model("aurora-2", "aurora-2", sees: true, []),
        Model("aurora-1-turbo", "Aurora 1 Turbo", sees: false, []),
        Model("aurora-1", "aurora-1", sees: false, []),
    ];

    /// <summary>One that can be used, two that cannot, and one that only has what costs extra.</summary>
    public static IReadOnlyList<AssistantReport> Assistants { get; } =
    [
        new(
            "codex", null,
            [
                new AssistantModel("aurora-3-flash", "Aurora 3 Flash", ["low", "medium", "high"], "low"),
                new AssistantModel("aurora-3-pro", "Aurora 3 Pro", ["low", "medium", "high", "xhigh"]),
            ],
            new AssistantPick("aurora-3-flash", "low")),
        new("agy", "login", [], null),
        new("dsh", "missing", [], null),
        new("qwen", null, [new AssistantModel("example.com/aurora-3-pro", "Aurora 3 Pro", ["high"], null, "example.com", true)], null),
    ];

    /// <summary>What the other program would say. Null when that never comes.</summary>
    public static ToStudio.ModelKey? Answer(FromStudio.ModelKey order)
    {
        var isKept = Fate == ModelFate.Kept || order.Action == KeyAction.Keep;
        if (order.Action != KeyAction.Check) return new ToStudio.ModelKey(order.Id, isKept && order.Action != KeyAction.Forget, null);
        return Fate == ModelFate.Slow ? null : new ToStudio.ModelKey(order.Id, isKept, Fate switch
        {
            ModelFate.Refused => Failed(ProblemKind.BadKey),
            ModelFate.Unreachable => Failed(ProblemKind.Unreachable),
            ModelFate.Empty => new ModelCheck([], null, null, null),
            // Somebody tests the chosen one, or wants to know which ones there are.
            _ => order.Access.Model is { IsNone: false } model
                ? new ModelCheck([], null, model.Traits, 0.84)
                : new ModelCheck(All, null, null, null),
        });
    }

    private static ModelCheck Failed(ProblemKind kind) => new([], new ModelProblem(kind), null, null);

    private static ModelChoice Model(string id, string name, bool sees, IReadOnlyList<string> efforts) =>
        new(id, name, new ModelTraits(sees, efforts, []));
}
