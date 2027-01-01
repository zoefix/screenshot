using System.Globalization;
using System.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>What hardly anybody has to change about a service and its model. All of it is in a group that is closed at first.</summary>
internal sealed class AdvancedCards
{
    /// <summary>In points: as long as the longest address of the services.</summary>
    private const double Widest = 380;

    private readonly PreferenceModel _preferences;
    private readonly ModelSetup _setup;
    private readonly StackPanel _part;
    private readonly SettingGroup _group;
    private readonly DraftField _address;
    private readonly ChoiceList<string> _protocols = new(TranslationWords.Protocol);
    private readonly TemperatureControl _temperature = new();
    private readonly DraftField _limit;
    private readonly ExtrasField _extras;
    private readonly SettingCard _addressCard;
    private readonly SettingCard _protocolCard;
    private readonly SettingCard _temperatureCard;
    private readonly SettingCard _limitCard;
    private readonly SettingCard _extrasCard;

    public AdvancedCards(SettingsPage page, ModelSetup setup)
    {
        (_preferences, _setup) = (page.Preferences, setup);
        _part = page.Part();
        _group = page.Group("translation.advanced", "\uE9E9", opens: true);
        _address = new DraftField(setup, Widest, text => setup.Lead(settings => settings.Endpoint, text.Trim()));
        _addressCard = page.Card(_group, "translation.address.other", _address);
        _protocolCard = page.Card(_group, "translation.protocol", _protocols.Control);
        _protocols.Chosen += protocol => setup.Lead(settings => settings.Protocol, protocol);
        _temperatureCard = page.Card(_group, "translation.temperature", _temperature, "translation.temperature.note");
        _temperature.Chosen += temperature => setup.Change(settings => settings.Temperature, temperature, ModelWish.Temperature);
        _limit = new DraftField(setup, 120, text => setup.Change(settings => settings.Limit, Number(text), ModelWish.Limit));
        _limitCard = page.Card(_group, "translation.limit", _limit, "translation.limit.note");
        _extras = new ExtrasField(text => setup.Change(settings => settings.Extras, text, ModelWish.Extras));
        _extrasCard = page.Card(_group, "translation.extras", note: "translation.extras.note");
        _group.Add(_extras);
        // It belongs to the card above it.
        _extras.Margin = new Thickness(56, 0, 16, 16);
    }

    internal ExtrasField Extras => _extras;

    public void Show()
    {
        if (_setup.Service is not { } service || _setup.Way is not { } way)
        {
            _part.Visibility = Visibility.Collapsed;
            return;
        }
        var (access, settings) = (way.Access, TranslationKey.OfService(service.Id));
        var site = service.Site(_preferences.Get(settings.Region));
        // The address of this one is among the first things that the user is asked for.
        _addressCard.Visibility = Shown(service.Name is not null);
        _address.Show(service.Id, _preferences.Get(settings.Endpoint), site.Endpoint(access.Protocol));
        _protocolCard.Visibility = Shown(site.Protocols.Count > 1);
        _protocolCard.Description = T(service.Name is null ? "translation.protocol.note.custom" : "translation.protocol.note");
        _protocols.Show([.. site.Protocols.Select(one => one.Protocol)], access.Protocol);

        // The others are about a model.
        var hasModel = _setup.IsConnected && !access.Model.IsNone;
        _temperatureCard.Visibility = Shown(hasModel && service.HasTemperature);
        _temperature.Show(access.Options.Temperature);
        _limitCard.Visibility = _extrasCard.Visibility = _extras.Visibility = Shown(hasModel);
        _limit.Show(service.Id, Written(access.Options.Limit), T("translation.automatic"));
        _extras.Show(service.Id, access.Options.Extras);
        _part.Visibility = Shown(_group.Tidy());
    }

    /// <summary>Opens when nobody answers at an address of the user, because that is where they can put it right.</summary>
    public void ShowMistake()
    {
        var isAboutAddress = _setup.Problem is { Kind: ProblemKind.BadAddress or ProblemKind.Unreachable };
        if (isAboutAddress && _setup.HasOwnAddress && _setup.Service is { Name: not null }) _group.Expander.IsExpanded = true;
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    private static string Written(int? limit) => limit?.ToString("N0", Languages.Culture(Texts.Language)) ?? "";

    /// <summary>Nothing leaves it to the app. Whoever types spaces or commas between the digits means the same number.</summary>
    private static int? Number(string text)
    {
        var digits = string.Concat(text.Normalize(NormalizationForm.FormKC).Where(char.IsAsciiDigit).Take(9));
        return int.TryParse(digits, NumberStyles.None, CultureInfo.InvariantCulture, out var number) ? number : null;
    }
}
