using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>Which model of a service translates, and how it works. There is nothing to choose before the service is connected.</summary>
internal sealed class ModelCards
{
    private readonly ModelSetup _setup;
    private readonly StackPanel _part;
    private readonly ChoiceList<string> _efforts = new(EffortName);
    private readonly SettingSwitch _picture = new();

    /// <summary>Stands where the list would be.</summary>
    private readonly TextBlock _fixed = Words(T("translation.effort.fixed"), "ReadingStyle");
    private readonly SettingCard _missing;
    private readonly SettingCard _refused;
    private readonly SettingCard _effortCard;
    private readonly SettingCard _pictureCard;

    /// <summary>A control changes because of the model, so it must not change the model in return.</summary>
    private bool _isShowing;

    public ModelCards(SettingsPage page, ModelSetup setup)
    {
        _setup = setup;
        _part = page.Part();
        Motion.LetAppear(_part);
        Picker = new ModelPicker(setup);
        page.Card("translation.model", "\uE950", Picker.Control);
        _missing = Notice(TextButton(T("translation.model.refresh"), setup.Refresh));
        _refused = Notice(TextButton(T("action.retry"), setup.Test));
        page.Add(_missing);
        page.Add(_refused);

        _effortCard = page.Card("translation.effort", "\uEA80", _efforts.Control, "translation.effort.note");
        _efforts.Chosen += effort => setup.Change(settings => settings.Effort, effort.Length > 0 ? effort : null, ModelWish.Effort);
        _pictureCard = page.Card("translation.picture", "\uE8B9", _picture);
        _picture.Changed += () =>
        {
            if (!_isShowing) setup.Change(settings => settings.SeesPicture, _picture.IsOn, ModelWish.Image);
        };
    }

    public ModelPicker Picker { get; }

    /// <param name="effort">Empty for what the app or the model finds right.</param>
    public static string EffortName(string effort) =>
        T(effort.Length > 0 ? $"translation.effort.{effort}" : "translation.effort.automatic");

    /// <summary>A card that is there only while there is something to say, with the way to change that.</summary>
    public static SettingCard Notice(FrameworkElement? way = null) =>
        new() { Style = Look("CautionCardStyle"), Glyph = "\uE7BA", Content = way, Visibility = Visibility.Collapsed };

    /// <param name="text">Null when there is nothing to say.</param>
    public static void Show(SettingCard notice, string? text)
    {
        if (text is not null) notice.Header = text;
        notice.Visibility = Shown(text is not null);
    }

    public void Show()
    {
        var (service, way, isConnected) = (_setup.Service, _setup.Way, _setup.IsConnected);
        _part.Visibility = Shown(isConnected);
        if (!isConnected || service is null || way is null) return;
        _isShowing = true;
        var choice = way.Access.Model;
        Picker.Show(choice);
        // A program on this computer tells about every model that it has. Others may have some that they do not list.
        Show(
            _missing,
            !_setup.LacksModels ? null
            : service.IsLocal ? Texts.Of("translation.model.empty", ServiceCards.NameOf(service))
            : T("translation.model.unlisted"));
        string[] refused = [.. TranslationWords.Refused(choice.Traits).Select(T)];
        Show(_refused, refused.Length == 0 ? null : Texts.Of("translation.refused", Listing.Join(refused, Texts.Language)));

        _effortCard.Visibility = _pictureCard.Visibility = Shown(!choice.IsNone);
        var efforts = _setup.Efforts;
        _effortCard.Content = efforts.Count > 0 ? _efforts.Control : (FrameworkElement)_fixed;
        _efforts.Show(["", .. efforts], _setup.Effort ?? "");
        var isBlind = choice.Traits.Sees == false;
        _pictureCard.IsEnabled = !isBlind;
        _pictureCard.Description = T(isBlind ? "translation.picture.blind" : "translation.picture.note");
        _picture.IsOn = way.Access.Options.SendsPicture && !isBlind;
        _isShowing = false;
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;
}
