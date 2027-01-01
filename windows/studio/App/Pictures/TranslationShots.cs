using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Pages;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Pictures;

/// <summary>Every state of the page about translations.</summary>
internal static class TranslationShots
{
    private const string Words = """
        [{"word":"Aurora"},{"word":"build","translation":"版本"},{"word":"pull request","translation":"PR"}]
        """;

    private static readonly ServiceSettings s_openAi = TranslationKey.OfService("openai");
    private static readonly ServiceSettings s_custom = TranslationKey.OfService("custom");

    /// <summary>With everything that it takes.</summary>
    private static readonly (Setting Setting, object? Value)[] s_connected =
    [
        (TranslationKey.Engine, "cloud"), (TranslationKey.Consent, "api.openai.com"), (s_openAi.Model, SampleModels.All[0].Text),
    ];

    private static readonly ModelChoice s_stubborn = SampleModels.All[2] with
    {
        Traits = SampleModels.All[2].Traits with { Without = [ModelWish.Effort, ModelWish.Temperature, ModelWish.Limit] },
    };

    public static IReadOnlyList<Shot> All { get; } =
    [
        Of("nobody", Coverage.Everything, []),

        // The one with the longest address for keys, and with several regions.
        Of("steps", Coverage.Everything, [(TranslationKey.Engine, "cloud"), (TranslationKey.CloudService, "qwen")]),
        Of("consent", Coverage.Languages, [(TranslationKey.Engine, "cloud")], Connect) with { IsCovered = true },
        Of("connecting", Coverage.Colors, [(TranslationKey.Engine, "cloud"), (TranslationKey.Consent, "api.openai.com")], Connect) with
        {
            Models = ModelFate.Slow, IsRestless = true,
        },
        Of("wrong", Coverage.Languages, [(TranslationKey.Engine, "cloud"), (TranslationKey.Consent, "api.openai.com")], Connect) with
        {
            Models = ModelFate.Refused,
        },
        Of(
            "custom", Coverage.Languages,
            [
                (TranslationKey.Engine, "cloud"), (TranslationKey.CloudService, "custom"), (s_custom.Endpoint, "models.example.com"),
            ],
            subject =>
            {
                Expand(subject);
                Connect(subject);
            }),

        Of("connected", Coverage.Everything, s_connected, subject => ModelsOf(subject).Test()) with { Models = ModelFate.Kept },
        Of("models", Coverage.Languages, s_connected, subject => PageOf(subject).Picker.Open()) with
        {
            Models = ModelFate.Kept, IsCovered = true,
        },
        Of("search", Coverage.Single, s_connected, subject =>
        {
            PageOf(subject).Picker.Open();
            PageOf(subject).Picker.Browser.Search("aurora3");
        }) with { Models = ModelFate.Kept, IsCovered = true },
        Of(
            "advanced", Coverage.Everything,
            [
                .. s_connected, (s_openAi.Model, s_stubborn.Text), (s_openAi.Temperature, 0.3), (s_openAi.Limit, 8000.0),
                (TranslationKey.Glossary, Words), (TranslationKey.ExcludedApps, "keepass.exe"),
            ],
            subject =>
            {
                Expand(subject);
                PageOf(subject).Extras.Write("""{ "model": "aurora-4" }""");
            }) with { Models = ModelFate.Kept },

        Of("local", Coverage.Languages, [(TranslationKey.Engine, "local")], Connect) with { Models = ModelFate.Unreachable },
        Of("local-empty", Coverage.Languages, [(TranslationKey.Engine, "local"), (TranslationKey.LocalService, "lmstudio")], Connect) with
        {
            Models = ModelFate.Empty,
        },

        Of("assistant", Coverage.Everything, [(TranslationKey.Engine, "assistant")]),
        Of(
            "assistant-used", Coverage.Languages,
            [
                (TranslationKey.Engine, "assistant"), (TranslationKey.Consent, "assistant/codex"),
                (TranslationKey.OfAssistant("codex").Model, "aurora-3-pro"),
            ]),
        Of("assistant-missing", Coverage.Languages, [(TranslationKey.Engine, "assistant"), (TranslationKey.Assistant, "dsh")]),
        Of("assistant-billed", Coverage.Languages, [(TranslationKey.Engine, "assistant"), (TranslationKey.Assistant, "qwen")]),
    ];

    /// <param name="then">What the user does as soon as the page knows everything.</param>
    private static Shot Of(
        string name, Coverage coverage, IReadOnlyList<(Setting Setting, object? Value)> changes, Action<Subject>? then = null) =>
        new($"settings-translation-{name}", WindowKind.Settings, subject => subject.Settings.Turn(Pane.Translation))
        {
            Coverage = coverage, Changes = changes, Then = then,
        };

    private static TranslationPage PageOf(Subject subject) => (TranslationPage)subject.Settings.Page!;

    private static ModelSetup ModelsOf(Subject subject) => subject.Desk.Translation.Models;

    private static void Expand(Subject subject) => subject.Settings.Page!.ExpandAll();

    private static void Connect(Subject subject)
    {
        // There is nothing to lay a question on before the page is in the window.
        subject.Settings.Page!.UpdateLayout();
        ModelsOf(subject).TypedKey = "no key at all";
        ModelsOf(subject).Connect();
    }
}
