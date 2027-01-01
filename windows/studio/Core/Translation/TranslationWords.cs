using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Translation;

/// <summary>How the settings put into words what has become of a service or an assistant.</summary>
public static class TranslationWords
{
    /// <summary>The key of the name of a service that has none of its own.</summary>
    public const string OtherService = "translation.service.custom";

    /// <summary>What has happened, and what to do about it.</summary>
    /// <param name="service">What people call it.</param>
    /// <param name="isLocal">It is a program on this computer.</param>
    public static Phrase Explain(ModelProblem problem, string service, bool isLocal) => problem.Kind switch
    {
        ProblemKind.BadAddress => new("translation.problem.address"),
        ProblemKind.NoKey => new("translation.problem.noKey"),
        ProblemKind.BadKey => new("translation.problem.badKey"),
        ProblemKind.NoCredit => new("translation.problem.noCredit"),
        ProblemKind.TooManyRequests => new("translation.problem.tooMany"),
        ProblemKind.UnknownModel => new("translation.problem.unknownModel"),
        ProblemKind.Overloaded => new("translation.problem.overloaded"),
        ProblemKind.TooLarge => new("translation.problem.tooLarge"),
        ProblemKind.Refused => new("translation.problem.refused"),
        ProblemKind.Unreachable when isLocal => new("translation.problem.notRunning", service),
        ProblemKind.Unreachable => new("translation.problem.unreachable"),
        ProblemKind.Other when problem.Status > 0 => new("translation.problem.other", problem.Status),
        // The others only happen to assistants, which have words of their own.
        _ => new("translation.problem.noAnswer"),
    };

    /// <summary>What is wrong with a service right now. Null when nothing is.</summary>
    public static Phrase? Trouble(ModelSetup setup, string service) => setup.Phase switch
    {
        ModelPhase.Failed when setup.Problem is { } problem => Explain(problem, service, setup.Service is { IsLocal: true }),
        ModelPhase.Unkept => new("translation.problem.unkept"),
        ModelPhase.Undeleted => new("translation.problem.undeleted"),
        _ => null,
    };

    /// <summary>How the connection with a service is.</summary>
    public static Phrase State(ModelSetup setup) => setup.Phase switch
    {
        ModelPhase.Busy => new("translation.state.busy"),
        ModelPhase.Ready when setup.Seconds is { } seconds =>
            new("translation.state.tested", FormattableString.Invariant($"{seconds:0.0}")),
        ModelPhase.Ready => new("translation.state.ready"),
        _ => new("translation.state.idle"),
    };

    /// <summary>
    /// What the user has asked for and the model does not accept, by the keys of the texts. Whatever only the app knows about is not in it.
    /// </summary>
    public static IReadOnlyList<string> Refused(ModelTraits traits) =>
        [.. ModelWish.All.Where(wish => traits.Without.Contains(wish)).Select(wish => $"translation.wish.{wish}")];

    /// <summary>Nobody translates these.</summary>
    public static string Protocol(string protocol) => protocol switch
    {
        "chat" => "OpenAI Chat Completions",
        "responses" => "OpenAI Responses",
        "messages" => "Anthropic Messages",
        "interactions" => "Google Interactions",
        _ => protocol,
    };
}
