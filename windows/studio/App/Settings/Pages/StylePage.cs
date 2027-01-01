using System.Diagnostics.CodeAnalysis;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Appearance;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>How finished images look. The preview stays in sight while everything else scrolls.</summary>
internal sealed partial class StylePage : SettingsPage
{
    /// <summary>
    /// Of the page, in points. With less than this the preview scrolls as well, or there would be no room for anything else.
    /// </summary>
    private const double Roomy = 540;

    /// <summary>What a photo was loaded for: its file, and as many pixels as the preview has.</summary>
    private readonly record struct PhotoKey(string File, int Width, int Height);

    private readonly StylePreview _preview = new(T("studio.style.preview"));
    private readonly StackPanel _stage;
    private readonly StackPanel _low;
    private readonly BackdropPicker _backdrops;
    private readonly ChoiceList<ImageFormat> _formats;

    private SettingCard _format;
    private (PhotoKey Key, Photo? Photo)? _loaded;
    private PhotoKey? _loading;
    private bool _isWaiting;
    private bool _glides;

    public StylePage(Desk desk, WindowFrame frame)
        : base(desk)
    {
        _low = Part();
        var styles = Binder.Segments(Key.Style, Choices.Styles.All, style => T(Catalogue.StyleText(style)));
        Presets = new PresetButton(Preferences);
        var choices = new FlowPanel { Spacing = 12 };
        choices.Children.Add(styles);
        choices.Children.Add(Presets.Control);
        ((INamedControl)styles).Introduce(T("studio.style.style"), "");
        var card = Card("studio.style.style", "", choices);
        Register("studio.presets", card);
        Binder.Follow(() => card.Description = T($"{Catalogue.StyleText(Preferences.Get(Key.Style))}.note"), Key.Style);
        _low.Children.Remove(card);
        _stage = Column(4, _preview, card);
        Head.Children.Add(_stage);

        AddShape();
        _backdrops = new BackdropPicker(desk, frame);
        AddBackdrop();
        _formats = new ChoiceList<ImageFormat>(NameOf);
        AddFormat();

        Binder.Follow(
            () => Refresh(glides: true), Key.Style, Key.FollowSystemCorners, Key.Shadow, Key.Backdrop, Key.BackdropPicture, Key.Ratio);
        // Whoever drags a slider wants to see at once what it does.
        Binder.Follow(
            () => Refresh(glides: false), Key.CornerRadius, Key.ShadowRoom, Key.BackdropColor, Key.BackdropPadding, Key.Watermark);
        _preview.Loaded += (_, _) => ShowLook(glides: false);
        desk.FormatsChanged += ShowFormats;
    }

    internal PresetButton Presets { get; }

    internal override void Leave()
    {
        base.Leave();
        _backdrops.Leave();
        Desk.FormatsChanged -= ShowFormats;
    }

    internal override void Fit(double margin, double height)
    {
        var isPinned = height >= Roomy;
        _preview.Height = isPinned ? Math.Clamp(Math.Round(height * 0.4), 200, 320) : 190;
        var (from, to) = isPinned ? (_low, Head) : (Head, _low);
        if (from.Children.Remove(_stage)) to.Children.Insert(0, _stage);
        base.Fit(margin, height);
    }

    // Corners and shadow

    private void AddShape()
    {
        var part = Part();
        Motion.LetAppear(part);
        Section("studio.style.shape");
        Card("studio.style.follow", "\uE734", Binder.Switch(Key.FollowSystemCorners), "studio.style.follow.note");

        var radius = Binder.Slider(Key.CornerRadius, 0, 40, Points);
        var radiusCard = Card("studio.style.radius", "\uE739", radius);
        // While the corners follow the advice, the slider shows what that is.
        Binder.Follow(
            () =>
            {
                var follows = Preferences.Get(Key.FollowSystemCorners);
                radius.Value = follows ? OutputLook.SystemCornerRadius : Preferences.Get(Key.CornerRadius);
                radiusCard.IsEnabled = !follows;
            },
            Key.FollowSystemCorners, Key.CornerRadius);

        Card(
            "studio.style.shadow", "\uEF1F",
            Binder.Segments(Key.Shadow, Choices.Shadows.All, shadow => T($"studio.shadow.{Choices.Shadows.Of(shadow)}")));

        var room = Binder.Slider(Key.ShadowRoom, 0, OutputLook.MostShadowRoom, Points);
        var roomCard = Card("studio.style.padding", "\uE9A6", room, "studio.style.padding.note");
        // Without a shadow there is no room for one either, and the slider shows that.
        Binder.Follow(
            () =>
            {
                var hasShadow = Preferences.Get(Key.Shadow) != ShadowChoice.None;
                room.Value = hasShadow ? Preferences.Get(Key.ShadowRoom) : 0;
                roomCard.IsEnabled = hasShadow;
            },
            Key.Shadow, Key.ShadowRoom);

        Binder.Follow(
            () =>
            {
                var style = Preferences.Get(Key.Style);
                part.Visibility = Shown(style != OutputStyle.Plain);
                roomCard.Visibility = Shown(style == OutputStyle.Transparent);
            },
            Key.Style);
    }

    // What is behind the image

    private void AddBackdrop()
    {
        var part = Part();
        Motion.LetAppear(part);
        Section("studio.style.backdrop");
        var backdrop = Card("studio.style.background", "\uEB9F", _backdrops);
        Binder.Follow(
            () =>
            {
                backdrop.Description = T($"studio.backdrop.{Choices.Backdrops.Of(Preferences.Get(Key.Backdrop))}");
                _backdrops.Show();
            },
            Key.Backdrop, Key.BackdropColor, Key.BackdropPicture);

        Card("studio.style.padding", "\uE9A6", Binder.Slider(Key.BackdropPadding, 16, 160, Points));
        Card(
            "studio.style.ratio", "\uE799",
            Binder.Choice(
                Key.Ratio, Choices.Ratios.All, ratio => ratio == OutputRatio.Free ? T("studio.ratio.free") : Choices.Ratios.Of(ratio)),
            "studio.style.ratio.note");

        var field = new WatermarkField(Preferences);
        var watermark = Card("studio.style.watermark", "\uE8D2", field, "studio.style.watermark.note");
        Binder.Follow(field.Show, Key.Watermark);
        Binder.Follow(
            () => watermark.Caution = HasRoomForWatermark() ? "" : T("studio.style.watermark.room"),
            Key.Watermark, Key.BackdropPadding, Key.Ratio);

        Binder.Follow(() => part.Visibility = Shown(Preferences.Get(Key.Style) == OutputStyle.Backdrop), Key.Style);
    }

    /// <summary>As for the image in the preview. Its shape makes a difference as soon as there is a ratio.</summary>
    private bool HasRoomForWatermark()
    {
        var look = OutputLook.Of(StyleSettings.Of(Preferences), OutputStyle.Backdrop);
        return look.Watermark is null || Watermark.Size(Pose.RoomAround(look).Bottom) is not null;
    }

    // The file that an image becomes

    [MemberNotNull(nameof(_format))]
    private void AddFormat()
    {
        Part();
        Section("studio.style.output");
        var group = Group("studio.style.format", "\uE8A5", _formats.Control);
        _format = group.Header;
        _formats.Chosen += format => Preferences.Set(Key.Format, format);
        Card(
            group, "studio.style.scale",
            Binder.Choice(Key.Scale, Choices.Scales.All, scale => T($"studio.scale.{Choices.Scales.Of(scale)}")));
        var quality = Card(group, "studio.style.quality", Binder.Slider(Key.Quality, 10, 100, Percent, factor: 100));
        Card(group, "studio.style.copy", Binder.Switch(Key.CopyWhenSaving));
        Binder.Follow(
            () =>
            {
                ShowFormats();
                quality.Visibility = Shown(Preferences.Get(Key.Format).HasQuality());
            },
            Key.Format, Key.Style);
    }

    /// <summary>What there is to choose from, and what is wrong with the one that is chosen.</summary>
    private void ShowFormats()
    {
        var format = Preferences.Get(Key.Format);
        _formats.Show(Choices.Offered(Desk.Formats, format), format);
        var isOpaque = !format.HasTransparency() && Preferences.Get(Key.Style) == OutputStyle.Transparent;
        _format.Caution = !format.IsWritable(Desk.Formats) ? Texts.Of("studio.style.format.missing", format.DisplayName())
            : isOpaque ? Texts.Of("studio.style.format.opaque", format.DisplayName())
            : "";
    }

    private string NameOf(ImageFormat format) =>
        format.IsWritable(Desk.Formats) ? format.DisplayName() : Texts.Of("studio.style.format.unavailable", format.DisplayName());

    // The preview

    /// <summary>A preset changes many settings at once, and the preview follows all of them in one go.</summary>
    private void Refresh(bool glides)
    {
        _glides |= glides;
        if (_isWaiting) return;
        _isWaiting = true;
        DispatcherQueue.TryEnqueue(() =>
        {
            ShowLook(_glides);
            (_isWaiting, _glides) = (false, false);
        });
    }

    private void ShowLook(bool glides)
    {
        // Nobody knows yet how many pixels it has.
        if (!_preview.IsLoaded) return;
        var look = OutputLook.Of(Preferences);
        if (PictureLoader.FileOf(look.Backdrop, Desk.About) is not { } file)
        {
            _preview.Show(look, null, glides);
            return;
        }
        var (width, height) = _preview.MostPixels;
        var key = new PhotoKey(file, width, height);
        if (_loaded is { } loaded && loaded.Key == key) _preview.Show(look, loaded.Photo, glides);
        // Until it is there, the preview stays as it is.
        else Load(key);
    }

    private async void Load(PhotoKey key)
    {
        if (_loading == key) return;
        _loading = key;
        var photo = await PictureLoader.Load(key.File, key.Width, key.Height);
        // Somebody may have chosen another one in the meantime.
        if (_loading != key) return;
        (_loaded, _loading) = ((key, photo), null);
        ShowLook(glides: true);
    }

    private static string Points(int value) => Texts.Of("studio.value.points", value);

    private static string Percent(int value) => Texts.Of("studio.value.percent", value);

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;
}
