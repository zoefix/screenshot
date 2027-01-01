using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>Which of the assistants on this computer translates, whether it can do that right now, and what it thinks with.</summary>
internal sealed class AssistantCards
{
    /// <summary>In points. Some models have their name and whose they are.</summary>
    private const double Widest = 400;

    private readonly TranslationFacts _facts;
    private readonly AssistantSetup _setup;
    private readonly StackPanel _part;
    private readonly ChoiceRow _row = new() { IsColumn = true, RowSpacing = 4 };

    /// <summary>What is known about each of them, in the order of the facts.</summary>
    private readonly List<(TextBlock State, ProgressRing Ring)> _states = [];
    private readonly ChoiceList<AssistantOffer> _models = new(offer => offer.Title);
    private readonly ChoiceList<string> _efforts = new(ModelCards.EffortName);
    private readonly Button _use;
    private readonly Button _stop;
    private readonly SettingCard _trouble = ModelCards.Notice();
    private readonly SettingCard _missing = ModelCards.Notice();
    private readonly SettingCard _connection;
    private readonly SettingCard _modelCard;
    private readonly SettingCard _effortCard;
    private readonly TextBlock _note = Words("", "NoteStyle");
    private bool _isAsking;

    public AssistantCards(SettingsPage page, AssistantSetup setup, TranslationFacts facts)
    {
        (_setup, _facts) = (setup, facts);
        _part = page.Part();
        Motion.LetAppear(_part);
        page.Section(Catalogue.EngineText(TranslationEngine.Assistant));
        var plan = Words(T("translation.assistant.plan"), "NoteStyle");
        plan.Margin = new Thickness(1, 0, 0, 6);
        page.Add(plan);
        foreach (var assistant in facts.Assistants) _row.Add(Choice(assistant), Look("SettingChoiceStyle"), assistant.Name);
        foreach (var button in _row.Buttons) ToolTipService.SetToolTip(button, null);
        ((INamedControl)_row).Introduce(T("translation.assistant"), "");
        _row.Chosen += index => setup.Choose(facts.Assistants[index].Id);
        page.Add(_row);
        page.Register("translation.assistant", _row);
        page.Add(_trouble);

        _use = TextButton("", setup.Use, "AccentButtonStyle");
        _stop = TextButton(T("translation.assistant.stop"), setup.Stop);
        _connection = page.Card("translation.connection", "", Row(0, _use, _stop));
        _models.Control.MaxWidth = Widest;
        _models.Chosen += offer => setup.ChooseModel(offer.Id);
        _modelCard = page.Card("translation.model", "\uE950", _models.Control);
        page.Add(_missing);
        _efforts.Chosen += setup.ChooseEffort;
        _effortCard = page.Card("translation.effort", "\uEA80", _efforts.Control, "translation.effort.note");
        _note.Margin = new Thickness(1, 6, 0, 12);
        page.Add(_note);
    }

    public void Show(bool isWanted)
    {
        _part.Visibility = Shown(isWanted);
        if (!isWanted) return;
        var (assistant, report) = (_setup.Assistant, _setup.Report);
        _row.Index = _facts.Assistants.TakeWhile(one => one != assistant).Count();
        foreach (var (one, (state, ring)) in _facts.Assistants.Zip(_states)) ShowState(one, state, ring);

        var canWork = report is { Trouble: null };
        ModelCards.Show(
            _trouble, report?.TroubleText is { } trouble ? Texts.Of($"translation.assistant.trouble.{trouble}", assistant.Name) : null);
        _connection.Visibility = Shown(canWork && (_setup.IsAllowed || _setup.HasModel));
        ShowConnection(assistant);

        // Without a usual one, only the choice of a model says who gets the texts.
        var hasChoice = canWork && (_setup.IsAllowed || report!.Usual is null);
        _modelCard.Visibility = Shown(hasChoice);
        ShowModels(report);
        ModelCards.Show(_missing, hasChoice && !_setup.HasModel ? Texts.Of("translation.assistant.choose", assistant.Name) : null);
        _effortCard.Visibility = Shown(hasChoice && _setup.Efforts.Count > 0);
        _efforts.Show(["", .. _setup.Efforts], _setup.Effort);

        var server = _setup.Chosen?.Server;
        // As long as nobody has chosen, nobody knows who gets the texts.
        _note.Visibility = Shown(server is not null || !canWork || _setup.HasModel);
        _note.Text = server is not null
            ? Texts.Of("translation.cloud.note", server)
            : Texts.Of("translation.assistant.note", assistant.Company);
        AskForConsent();
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    /// <summary>Whose it is below its name, and at the end of the line whether it can be used.</summary>
    private CardPanel Choice(AssistantFacts assistant)
    {
        var words = Column(0, Words(assistant.Name), Words(assistant.Company, "NoteStyle"));
        var state = Words("", "ReadingStyle");
        var ring = new ProgressRing { Width = 16, Height = 16, MinWidth = 0, MinHeight = 0, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetAccessibilityView(ring, AccessibilityView.Raw);
        _states.Add((state, ring));
        words.VerticalAlignment = VerticalAlignment.Center;
        var panel = new CardPanel();
        panel.Children.Add(new Border());
        panel.Children.Add(words);
        panel.Children.Add(Row(0, state, ring));
        return panel;
    }

    private void ShowState(AssistantFacts assistant, TextBlock state, ProgressRing ring)
    {
        var report = _setup.Reports.GetValueOrDefault(assistant.Id);
        state.Text = report is null ? ""
            : report.TroubleText is { } trouble ? T($"translation.assistant.state.{trouble}")
            : T("translation.state.ready");
        state.Visibility = Shown(report is not null);
        var isUnknown = report is null && _setup.IsLooking;
        (ring.IsActive, ring.Visibility) = (isUnknown, Shown(isUnknown));
        var button = _row.Buttons[_facts.Assistants.TakeWhile(one => one != assistant).Count()];
        AutomationProperties.SetName(button, $"{assistant.Name}, {assistant.Company}");
        AutomationProperties.SetItemStatus(button, state.Text);
    }

    private void ShowConnection(AssistantFacts assistant)
    {
        var isInUse = _setup.IsAllowed && _setup.HasModel;
        _connection.Description = T(isInUse ? "translation.state.ready" : "translation.assistant.unused");
        (_connection.Glyph, _connection.Style) =
            isInUse ? ("\uE930", Look("GoodCardStyle")) : ("\uE71B", Look("CardStyle"));
        _use.Content = Texts.Of("translation.assistant.use", assistant.Name);
        _use.Visibility = Shown(!_setup.IsAllowed);
        _stop.Visibility = Shown(_setup.IsAllowed);
    }

    /// <summary>What it has, with those marked that cost extra, and before them what it uses as long as nobody has chosen.</summary>
    private void ShowModels(AssistantReport? report)
    {
        var usual = report?.Usual is null ? T("translation.model.none")
            : _setup.UsualModel is { } name ? Texts.Of("translation.assistant.automatic", name)
            : T("translation.assistant.automatic.plain");
        AssistantOffer[] offers =
        [
            new("", usual),
            .. (report?.Models ?? []).Select(model => new AssistantOffer(model.Id, model.Title(T("translation.assistant.billed")))),
        ];
        _models.Show(offers, offers.FirstOrDefault(offer => offer.Id == _setup.Selected) ?? offers[0]);
    }

    /// <summary>
    /// Nothing goes to a company before the user has agreed to that. A model that is billed by use may even be somewhere else, and then the
    /// question says where.
    /// </summary>
    private async void AskForConsent()
    {
        if (_isAsking || _setup.AsksAbout is not { } assistant) return;
        _isAsking = true;
        var (wanted, agrees) = (_setup.Wanted, false);
        try
        {
            agrees = await Dialogs.Ask(
                _part, Texts.Of("translation.consent.title", assistant.Name),
                Words(Texts.Of("translation.assistant.consent", assistant.Name, wanted?.Server ?? assistant.Company)),
                T("translation.assistant.agree"), isHarmless: false);
        }
        // Then nobody has agreed.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        _isAsking = false;
        // Somebody may be asked about another one by now.
        if (_setup.AsksAbout != assistant || _setup.Wanted != wanted) return;
        if (agrees) _setup.Agree();
        else _setup.Refuse();
    }

    /// <param name="Id">Empty for what the assistant finds right.</param>
    private sealed record AssistantOffer(string Id, string Title);
}
