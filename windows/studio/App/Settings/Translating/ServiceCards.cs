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

/// <summary>
/// The service that has a model, and the connection with it. As long as there is none, the cards say step by step what to do, for those who
/// have never heard of a key.
/// </summary>
internal sealed class ServiceCards
{
    private const double Widest = 320;

    private readonly PreferenceModel _preferences;
    private readonly TranslationFacts _facts;
    private readonly ModelSetup _setup;
    private readonly StackPanel _part;
    private readonly TextBlock _title;
    private readonly ChoiceList<ServiceFacts> _services = new(NameOf);
    private readonly ChoiceList<string> _regions = new(region => T($"translation.region.{region}"));
    private readonly DraftField _address;
    private readonly KeyEntry _key;
    private readonly Button _test;
    private readonly ProgressRing _ring = new()
    {
        Width = 20, Height = 20, MinWidth = 0, MinHeight = 0, VerticalAlignment = VerticalAlignment.Center,
    };

    private readonly SettingCard _serviceCard;
    private readonly SettingCard _regionCard;
    private readonly SettingCard _addressCard;
    private readonly SettingCard _pageCard;
    private readonly SettingCard _keyCard;
    private readonly SettingCard _connection;
    private readonly TextBlock _note = Words("", "NoteStyle");

    /// <summary>The page for keys that the link leads to.</summary>
    private string _page = "";
    private bool _isAsking;

    public ServiceCards(SettingsPage page, ModelSetup setup, TranslationFacts facts)
    {
        (_preferences, _facts, _setup) = (page.Preferences, facts, setup);
        _part = page.Part();
        Motion.LetAppear(_part);
        _title = page.Section(Catalogue.EngineText(TranslationEngine.Cloud));
        _serviceCard = page.Card("translation.service", "\uE753", _services.Control);
        _services.Control.MaxWidth = Widest;
        _services.Chosen += service => page.Binder.Take(
            service.IsLocal ? TranslationKey.LocalService : TranslationKey.CloudService, service.Id);
        _regionCard = page.Card("translation.region", "\uE774", _regions.Control, "translation.region.note");
        _regions.Chosen += region => setup.Lead(settings => settings.Region, region);

        _address = new DraftField(setup, Widest, text => setup.Lead(settings => settings.Endpoint, text.Trim()));
        _addressCard = page.Card("translation.address", "\uE71B", _address);
        _pageCard = page.Card("translation.key.get", "\uE8D7", note: "translation.key.get.note");
        _key = new KeyEntry(setup);
        _keyCard = page.Card("translation.key", "\uE77F", _key);

        AutomationProperties.SetAccessibilityView(_ring, AccessibilityView.Raw);
        _test = TextButton(T("translation.test"), setup.Test);
        var buttons = Row(8, _test, TextButton(T("translation.disconnect"), setup.Disconnect));
        _connection = page.Card("translation.connection", "", Row(12, _ring, buttons));
        // Whoever looks for the key finds what has become of it.
        page.Register("translation.key", _connection);
        Motion.LetAppear(_connection);
        _note.Margin = new Thickness(1, 6, 0, 12);
        page.Add(_note);
    }

    public static string NameOf(ServiceFacts service) => service.Name ?? T(TranslationWords.OtherService);

    public void Show()
    {
        var (service, way) = (_setup.Service, _setup.Way);
        _part.Visibility = Shown(service is not null);
        if (service is null || way is null) return;
        var (isConnected, settings) = (_setup.IsConnected, TranslationKey.OfService(service.Id));
        var site = service.Site(_preferences.Get(settings.Region));
        _title.Text = T(Catalogue.EngineText(service.IsLocal ? TranslationEngine.Local : TranslationEngine.Cloud));
        _services.Show(_facts.ServicesAt(service.IsLocal), service);
        _regionCard.Visibility = Shown(service.Sites.Count > 1);
        _regions.Show([.. service.Sites.Select(one => one.Region)], site.Region);
        // Only the user knows where this one is.
        _addressCard.Visibility = Shown(service.Name is null);
        _address.Show(service.Id, _preferences.Get(settings.Endpoint), "https://api.example.com/v1");

        if (isConnected) ShowConnection();
        else ShowSteps(service, site);
        _pageCard.Visibility = Shown(!isConnected && site.KeyPage.Length > 0);
        _keyCard.Visibility = Shown(!isConnected);
        _connection.Visibility = Shown(isConnected);
        ShowTrouble(service, isConnected);

        _note.Visibility = Shown(!way.IsOnThisComputer);
        var getsPicture = way.Access.Options.SendsPicture && way.Access.Model.Traits.MaySee;
        _note.Text = Texts.Of(
            getsPicture ? "translation.cloud.note" : "translation.cloud.note.text", way.Host ?? T("translation.address.above"));
        AskForConsent(service);
    }

    /// <summary>What has become of it, for those who do not see it.</summary>
    public void Tell()
    {
        if (_setup.Service is not { } service) return;
        var trouble = TranslationWords.Trouble(_setup, NameOf(service));
        // Taking back a connection is nothing to talk about, unless something is left of it.
        if (trouble is null && _setup.Phase != ModelPhase.Ready) return;
        Speaker.Say(_part, (trouble ?? TranslationWords.State(_setup)).In(T));
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    /// <summary>What to do, one step after the other.</summary>
    private void ShowSteps(ServiceFacts service, SiteFacts site)
    {
        var count = 0;
        // Without a page for keys, nobody knows where people get an account, or whether they need one.
        Introduce(_serviceCard, "translation.step.service", site.KeyPage.Length > 0 ? T("translation.step.service.note") : "");
        _serviceCard.Glyph = service.IsLocal ? "\uE977" : "\uE753";
        if (service.Name is null) Introduce(_addressCard, "translation.address", "");
        if (site.KeyPage.Length > 0)
        {
            Introduce(_pageCard, "translation.key.get", T("translation.key.get.note"));
            Lead(site.KeyPage);
        }
        var isKept = _setup.HasKey == true && _setup.Problem is not { IsAboutKey: true };
        Introduce(
            _keyCard, service.IsLocal ? "translation.connect" : "translation.key.prompt",
            service.IsLocal ? Texts.Of("translation.local.note", NameOf(service))
            : isKept ? T("translation.state.kept")
            : T(service.NeedsKey ? "translation.key.paste.note" : "translation.key.optional"));
        _keyCard.Glyph = service.IsLocal ? "\uE71B" : "\uE77F";
        _key.Show(hasField: !service.IsLocal);

        void Introduce(SettingCard card, string key, string note) =>
            (card.Header, card.Description) = ($"{++count}. {T(key)}", note);
    }

    /// <summary>The link says where it leads, because people are about to sign in there.</summary>
    private void Lead(string page)
    {
        if (page == _page) return;
        _page = page;
        _pageCard.Content = LinkButton(new Uri(page).Host, page);
    }

    private void ShowConnection()
    {
        (_serviceCard.Header, _serviceCard.Description) = (T("translation.service"), "");
        (_addressCard.Header, _addressCard.Description) = (T("translation.address"), "");
        var state = TranslationWords.State(_setup).In(T);
        _connection.Description = _setup.HasKey == true ? $"{state} · {T("translation.state.kept")}" : state;
        (_connection.Glyph, _connection.Style) = _setup.Phase switch
        {
            ModelPhase.Ready => ("\uE930", Look("GoodCardStyle")),
            ModelPhase.Failed or ModelPhase.Undeleted => ("\uE7BA", Look("CautionCardStyle")),
            _ => ("\uE71B", Look("CardStyle")),
        };
        var isBusy = _setup.Phase == ModelPhase.Busy;
        (_ring.IsActive, _ring.Visibility) = (isBusy, Shown(isBusy));
        _test.IsEnabled = !isBusy && !_setup.Choice.IsNone;
    }

    /// <summary>What is wrong is said where somebody can do something about it.</summary>
    private void ShowTrouble(ServiceFacts service, bool isConnected)
    {
        var trouble = TranslationWords.Trouble(_setup, NameOf(service))?.In(T) ?? "";
        var place = service.Name is null && _setup.Problem is { Kind: ProblemKind.BadAddress } ? _addressCard
            : isConnected ? _connection
            : _keyCard;
        foreach (var card in new[] { _addressCard, _connection, _keyCard }) card.Caution = card == place ? trouble : "";
    }

    /// <summary>Nothing goes to another computer before the user has agreed to that.</summary>
    private async void AskForConsent(ServiceFacts service)
    {
        if (_isAsking || _setup.AsksAboutHost is not { } host) return;
        _isAsking = true;
        var agrees = false;
        try
        {
            agrees = await Dialogs.Ask(
                _part, Texts.Of("translation.consent.title", NameOf(service)), Words(Texts.Of("translation.consent.note", host)),
                T("translation.consent.agree"), isHarmless: false);
        }
        // Then nobody has agreed.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        _isAsking = false;
        // Another address may have taken its place in the meantime.
        if (_setup.AsksAboutHost != host) return;
        if (agrees) _setup.Agree();
        else _setup.Refuse();
    }
}
