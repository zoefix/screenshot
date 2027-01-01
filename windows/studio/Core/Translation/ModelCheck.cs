using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <summary>What became of the attempt to reach a service.</summary>
/// <param name="Models">The youngest ones first. Empty when the service does not say, or when there was a problem.</param>
/// <param name="Problem">Null when everything is fine.</param>
/// <param name="Traits">What the attempt has shown about the chosen model.</param>
/// <param name="Seconds">How long that one has needed for a few words.</param>
public sealed record ModelCheck(IReadOnlyList<ModelChoice> Models, ModelProblem? Problem, ModelTraits? Traits, double? Seconds);

/// <summary>Why a model has not done what it was asked for (windows/translation/src/problem.rs).</summary>
/// <param name="Seconds">How long to wait, if the service says so.</param>
/// <param name="Status">What the service has answered, or 0. Only for <see cref="ProblemKind.Other"/>.</param>
public sealed record ModelProblem(ProblemKind Kind, int? Seconds = null, int Status = 0)
{
    /// <summary>The names in the messages.</summary>
    public static Names<ProblemKind> Names { get; } = new(
        (ProblemKind.BadAddress, "bad-address"), (ProblemKind.NoKey, "no-key"), (ProblemKind.BadKey, "bad-key"),
        (ProblemKind.NoCredit, "no-credit"), (ProblemKind.TooManyRequests, "too-many-requests"),
        (ProblemKind.UnknownModel, "unknown-model"), (ProblemKind.Overloaded, "overloaded"), (ProblemKind.TooLarge, "too-large"),
        (ProblemKind.Refused, "refused"), (ProblemKind.NoAnswer, "no-answer"), (ProblemKind.Unreachable, "unreachable"),
        (ProblemKind.Missing, "missing"), (ProblemKind.SignedOut, "signed-out"), (ProblemKind.TooOld, "too-old"),
        (ProblemKind.Strange, "strange"), (ProblemKind.Other, "other"));

    /// <summary>The user has to put in another key.</summary>
    public bool IsAboutKey => Kind is ProblemKind.BadKey or ProblemKind.NoKey;
}

public enum ProblemKind
{
    /// <summary>The address is none, or not one that anything may be sent to.</summary>
    BadAddress,

    /// <summary>There is no key for this address.</summary>
    NoKey,
    BadKey,

    /// <summary>The account is out of money, or has reached a limit that its owner has set.</summary>
    NoCredit,
    TooManyRequests,
    UnknownModel,
    Overloaded,
    TooLarge,
    Refused,

    /// <summary>There was an answer, but no translation in it.</summary>
    NoAnswer,

    /// <summary>Nobody answers at the address, or there is no network.</summary>
    Unreachable,

    // The next ones only happen to assistants.
    Missing,
    SignedOut,
    TooOld,
    Strange,
    Other,
}
