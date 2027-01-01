using System.Text.Json;
using static Screenshot.Studio.Translation.ModelJson;

namespace Screenshot.Studio.Translation;

/// <summary>What there is to know about an assistant without asking it anything (windows/translation/src/assistant.rs).</summary>
/// <param name="Assistant">What the core calls it.</param>
/// <param name="Trouble">Why it cannot be used, in the words of the program that asks it. Null when it can be used.</param>
/// <param name="Usual">What it thinks with as long as the user has not chosen. Null if it does nothing before that.</param>
public sealed record AssistantReport(string Assistant, string? Trouble, IReadOnlyList<AssistantModel> Models, AssistantPick? Usual)
{
    /// <summary>The program has said nothing about it.</summary>
    public const string Silence = "other";

    /// <summary>Those that have texts of their own. The others are too seldom for that.</summary>
    private static readonly string[] s_told = ["missing", "login", "old", "strange", "rights", "limit", "offline"];

    /// <summary>A part of the keys of the texts about the trouble. Null when there is none.</summary>
    public string? TroubleText => Trouble is null || s_told.Contains(Trouble) ? Trouble : Silence;

    internal static AssistantReport Read(JsonElement report) => new(
        Word(report, "assistant"), Part(report, "trouble")?.GetString(),
        Part(report, "models") is { } models ? [.. models.EnumerateArray().Select(AssistantModel.Read)] : [],
        Part(report, "usual") is { } usual ? new AssistantPick(Word(usual, "model"), Part(usual, "effort")?.GetString()) : null);
}

/// <param name="Efforts">How hard it can think, from little to much. Empty if there is nothing to choose.</param>
/// <param name="Effort">How hard it thinks by itself, as far as anybody knows.</param>
/// <param name="By">Who offers it, if there is more than one way to it. The server that gets the texts if it is paid.</param>
/// <param name="IsPaid">Every word of it costs money. It is not used before the user has chosen it.</param>
public sealed record AssistantModel(
    string Id, string Name, IReadOnlyList<string> Efforts, string? Effort = null, string? By = null, bool? IsPaid = null)
{
    /// <summary>Who gets the texts if that is not simply the company of the assistant.</summary>
    public string? Server => IsPaid == true ? By : null;

    /// <summary>With whose it is where there is more than one, and whether every word of it is billed.</summary>
    /// <param name="billed">What people read about the second one.</param>
    public string Title(string billed)
    {
        string?[] about = [By, IsPaid == true ? billed : null];
        var known = about.OfType<string>().ToList();
        return known.Count == 0 ? Name : $"{Name} – {string.Join(", ", known)}";
    }

    internal static AssistantModel Read(JsonElement model) => new(
        Word(model, "id"), Word(model, "name"), Part(model, "efforts") is { } efforts ? Words(efforts) : [],
        Part(model, "effort")?.GetString(), Part(model, "by")?.GetString(), Part(model, "paid")?.GetBoolean());
}

/// <summary>A model, and how hard it is to think.</summary>
public sealed record AssistantPick(string Model, string? Effort);
