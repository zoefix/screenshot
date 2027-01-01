using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Keeping;
using Screenshot.Studio.Settings.Translating;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>
/// Into which languages something is translated, and by whom. Below that is only what belongs to whoever translates, and at the end the
/// words and the programs that are treated in another way.
/// </summary>
internal sealed partial class TranslationPage : SettingsPage
{
    /// <summary>Nobody comes first, because that is what the app begins with.</summary>
    private static readonly IReadOnlyList<TranslationEngine> s_engines = Choices.Engines.All;

    private readonly Window _window;
    private readonly ModelSetup _models;
    private readonly AssistantSetup _assistants;
    private readonly ServiceCards _service;
    private readonly ModelCards _model;
    private readonly AdvancedCards _advanced;
    private readonly AssistantCards _assistant;
    private readonly ProgramRows _programs;

    public TranslationPage(Desk desk, WindowFrame frame)
        : base(desk)
    {
        _window = frame.Window;
        (_models, _assistants) = (desk.Translation.Models, desk.Translation.Assistants);
        var facts = desk.Translation.Guide.Facts;
        AddLanguages(new TranslationLanguages(Preferences, facts.Languages));
        AddEngines();
        _service = new ServiceCards(this, _models, facts);
        _model = new ModelCards(this, _models);
        _advanced = new AdvancedCards(this, _models);
        _assistant = new AssistantCards(this, _assistants, facts);

        Part().Margin = new Thickness(0, 24, 0, 0);
        new GlossaryRows(Preferences).Connect(
            Group("translation.glossary", "\uE82D", note: "translation.glossary.note", opens: true), Binder);
        _programs = new ProgramRows(desk, frame, TranslationKey.ExcludedApps, "translation.excluded.message");
        var excluded = Group("translation.excluded", "\uE71D", _programs.Button, "translation.excluded.note");
        _programs.Connect(excluded, Binder);
        Binder.Follow(
            () =>
            {
                // Whoever else translates gets to see everything, because nothing leaves this computer.
                var isSent = Engine is TranslationEngine.Cloud or TranslationEngine.Assistant;
                excluded.Expander.Visibility = excluded.Header.Visibility = isSent ? Visibility.Visible : Visibility.Collapsed;
            },
            TranslationKey.Engine);

        _models.Changed += ShowModel;
        _models.Finished += Tell;
        _assistants.Changed += ShowAssistant;
        Binder.Follow(
            _models.Open,
            [
                TranslationKey.Engine, TranslationKey.CloudService, TranslationKey.LocalService,
                .. TranslationKey.OfAllServices(service => service.Region), .. TranslationKey.OfAllServices(service => service.Protocol),
                .. TranslationKey.OfAllServices(service => service.Endpoint),
            ]);
        Binder.Follow(MeetAssistants, TranslationKey.Engine);
        Binder.Follow(
            ShowModel,
            [TranslationKey.Consent, .. TranslationKey.Services.SelectMany(service => TranslationKey.OfService(service).All)]);
        Binder.Follow(
            ShowAssistant,
            [
                TranslationKey.Consent, TranslationKey.Assistant,
                .. TranslationKey.Assistants.SelectMany(assistant => TranslationKey.OfAssistant(assistant).All),
            ]);
        _programs.Look();
        _window.Activated += OnActivated;
    }

    /// <summary>The list of models.</summary>
    internal ModelPicker Picker => _model.Picker;

    /// <summary>What is added to every request.</summary>
    internal ExtrasField Extras => _advanced.Extras;

    private TranslationEngine Engine => Preferences.Get(TranslationKey.Engine);

    internal override void Leave()
    {
        base.Leave();
        _window.Activated -= OnActivated;
        _models.Changed -= ShowModel;
        _models.Finished -= Tell;
        _assistants.Changed -= ShowAssistant;
        _models.Leave();
        _assistants.Leave();
    }

    private void AddLanguages(TranslationLanguages languages)
    {
        var (target, second) = (new ChoiceList<LanguageFacts>(NameOf), new ChoiceList<LanguageFacts>(NameOf));
        Card("translation.target", "\uE8C1", target.Control);
        var card = Card("translation.second", "\uE8AB", second.Control);
        target.Chosen += language => Binder.Take(TranslationKey.Target, language.Tag);
        second.Chosen += language => Binder.Take(TranslationKey.Second, language.Tag);
        Binder.Follow(
            () =>
            {
                var first = languages.Target(Texts.Language);
                target.Show(Desk.Translation.Guide.Facts.Languages, first);
                second.Show(languages.BesidesTarget(Texts.Language), languages.Second(Texts.Language, Computer.PreferredLanguages()));
                card.Description = Texts.Of("translation.second.note", first.Name);
            },
            TranslationKey.Target, TranslationKey.Second);

        // Everybody finds a language best by the name that it has for those who speak it.
        static string NameOf(LanguageFacts language) => language.Name;
    }

    /// <summary>A card for each, because the difference takes a few words.</summary>
    private void AddEngines()
    {
        Section("translation.engine");
        var row = new ChoiceRow { IsColumn = true, RowSpacing = 4 };
        for (var index = 0; index < s_engines.Count; index++)
        {
            var text = Catalogue.EngineText(s_engines[index]);
            var (name, note) = (T(text), T($"{text}.note"));
            row.Add(Column(0, Words(name), Words(note, "NoteStyle")), Look("SettingChoiceStyle"), name);
            AutomationProperties.SetFullDescription(row.Buttons[index], note);
            // The card says it itself.
            ToolTipService.SetToolTip(row.Buttons[index], null);
        }
        ((INamedControl)row).Introduce(T("translation.engine"), "");
        row.Chosen += index => Binder.Take(TranslationKey.Engine, s_engines[index]);
        Binder.Follow(() => row.Index = s_engines.TakeWhile(engine => engine != Engine).Count(), TranslationKey.Engine);
        Add(row);
        Register("translation.engine", row);
    }

    private void ShowModel()
    {
        _service.Show();
        _model.Show();
        _advanced.Show();
    }

    private void ShowAssistant() => _assistant.Show(Engine == TranslationEngine.Assistant);

    /// <summary>Looks who is there as soon as somebody wants to know.</summary>
    private void MeetAssistants()
    {
        if (Engine == TranslationEngine.Assistant) _assistants.Open();
        else _assistants.Leave();
        ShowAssistant();
    }

    private void Tell()
    {
        _advanced.ShowMistake();
        _service.Tell();
    }

    /// <summary>Whoever comes back may have installed an assistant meanwhile, or signed in to it, or opened another program.</summary>
    private void OnActivated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState == WindowActivationState.Deactivated) return;
        _programs.Look();
        if (Engine == TranslationEngine.Assistant && _assistants is { IsLooking: false, Report.Trouble: not null }) _assistants.Open();
    }
}
