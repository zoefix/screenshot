using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Appearance;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>
/// The cards about how finished images look: their shape, what is behind them, and the file that they become. The page of the settings has
/// them for all images to come, and the editor has them next to a single one.
/// </summary>
internal abstract partial class LookPage : SettingsPage
{
    private readonly List<Action> _styled = [];
    private readonly BackdropPicker _backdrops;
    private readonly ChoiceList<ImageFormat> _formats;
    private SettingCard? _format;

    protected LookPage(Desk desk, WindowFrame frame)
        : base(desk)
    {
        _backdrops = new BackdropPicker(desk, frame, IsNarrow);
        _formats = new ChoiceList<ImageFormat>(NameOf);
        desk.FormatsChanged += ShowFormats;
    }

    /// <summary>Of the images that this is about.</summary>
    protected abstract OutputStyle ImageStyle { get; }

    /// <summary>There is not much room, so the cards have no signs, and the samples lie in two rows.</summary>
    protected virtual bool IsNarrow => false;

    internal override void Leave()
    {
        base.Leave();
        _backdrops.Leave();
        Desk.FormatsChanged -= ShowFormats;
    }

    /// <summary>Does something now, and again whenever the images have another style.</summary>
    protected void FollowStyle(Action show)
    {
        _styled.Add(show);
        show();
    }

    /// <summary>The images have another style now.</summary>
    protected void ShowStyle()
    {
        foreach (var show in _styled) show();
    }

    protected static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    // Corners and shadow

    protected void AddShape()
    {
        var part = Part();
        Motion.LetAppear(part);
        Section("studio.style.shape");
        Card("studio.style.follow", Glyph("\uE734"), Binder.Switch(Key.FollowSystemCorners), "studio.style.follow.note");

        var radius = Binder.Slider(Key.CornerRadius, 0, 40, Points);
        var radiusCard = Card("studio.style.radius", Glyph("\uE739"), radius);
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
            "studio.style.shadow", Glyph("\uEF1F"),
            Binder.Segments(Key.Shadow, Choices.Shadows.All, shadow => T($"studio.shadow.{Choices.Shadows.Of(shadow)}")));

        var room = Binder.Slider(Key.ShadowRoom, 0, OutputLook.MostShadowRoom, Points);
        var roomCard = Card("studio.style.padding", Glyph("\uE9A6"), room, "studio.style.padding.note");
        // Without a shadow there is no room for one either, and the slider shows that.
        Binder.Follow(
            () =>
            {
                var hasShadow = Preferences.Get(Key.Shadow) != ShadowChoice.None;
                room.Value = hasShadow ? Preferences.Get(Key.ShadowRoom) : 0;
                roomCard.IsEnabled = hasShadow;
            },
            Key.Shadow, Key.ShadowRoom);

        FollowStyle(() =>
        {
            part.Visibility = Shown(ImageStyle != OutputStyle.Plain);
            roomCard.Visibility = Shown(ImageStyle == OutputStyle.Transparent);
        });
    }

    // What is behind the image

    protected void AddBackdrop()
    {
        var part = Part();
        Motion.LetAppear(part);
        Section("studio.style.backdrop");
        var backdrop = Card("studio.style.background", Glyph("\uEB9F"), _backdrops);
        Binder.Follow(
            () =>
            {
                backdrop.Description = T($"studio.backdrop.{Choices.Backdrops.Of(Preferences.Get(Key.Backdrop))}");
                _backdrops.Show();
            },
            Key.Backdrop, Key.BackdropColor, Key.BackdropPicture);

        Card("studio.style.padding", Glyph("\uE9A6"), Binder.Slider(Key.BackdropPadding, 16, 160, Points));
        Card(
            "studio.style.ratio", Glyph("\uE799"),
            Binder.Choice(
                Key.Ratio, Choices.Ratios.All, ratio => ratio == OutputRatio.Free ? T("studio.ratio.free") : Choices.Ratios.Of(ratio)),
            "studio.style.ratio.note");

        var field = new WatermarkField(Preferences);
        var watermark = Card("studio.style.watermark", Glyph("\uE8D2"), field, "studio.style.watermark.note");
        Binder.Follow(field.Show, Key.Watermark);
        Binder.Follow(
            () => watermark.Caution = HasRoomForWatermark() ? "" : T("studio.style.watermark.room"),
            Key.Watermark, Key.BackdropPadding, Key.Ratio);

        FollowStyle(() => part.Visibility = Shown(ImageStyle == OutputStyle.Backdrop));
    }

    /// <summary>As for the image in the preview. Its shape makes a difference as soon as there is a ratio.</summary>
    private bool HasRoomForWatermark()
    {
        var look = OutputLook.Of(StyleSettings.Of(Preferences), OutputStyle.Backdrop);
        return look.Watermark is null || Watermark.Size(Pose.RoomAround(look).Bottom) is not null;
    }

    // The file that an image becomes

    protected void AddFormat()
    {
        Part();
        Section("studio.style.output");
        AddSize();
        var group = Group("studio.style.format", Glyph("\uE8A5"), _formats.Control);
        _format = group.Header;
        _formats.Chosen += format => Preferences.Set(Key.Format, format);
        var scale = Card(
            group, "studio.style.scale", Binder.Choice(Key.Scale, Choices.Scales.All, one => T($"studio.scale.{Choices.Scales.Of(one)}")));
        var quality = Card(group, "studio.style.quality", Binder.Slider(Key.Quality, 10, 100, Percent, factor: 100));
        var copy = Card(group, "studio.style.copy", Binder.Switch(Key.CopyWhenSaving));
        // Without a sign above them there is nothing to stand below.
        if (IsNarrow) scale.Padding = quality.Padding = copy.Padding = new Thickness(16, 12, 16, 12);
        Binder.Follow(
            () =>
            {
                ShowFormats();
                quality.Visibility = Shown(Preferences.Get(Key.Format).HasQuality());
            },
            Key.Format);
        FollowStyle(ShowFormats);
    }

    /// <summary>What comes before the format, if there is anything.</summary>
    protected virtual void AddSize()
    {
    }

    /// <summary>What there is to choose from, and what is wrong with the one that is chosen.</summary>
    private void ShowFormats()
    {
        if (_format is null) return;
        var format = Preferences.Get(Key.Format);
        _formats.Show(Choices.Offered(Desk.Formats, format), format);
        var isOpaque = !format.HasTransparency() && ImageStyle == OutputStyle.Transparent;
        _format.Caution = !format.IsWritable(Desk.Formats) ? Texts.Of("studio.style.format.missing", format.DisplayName())
            : isOpaque ? Texts.Of("studio.style.format.opaque", format.DisplayName())
            : "";
    }

    private string NameOf(ImageFormat format) =>
        format.IsWritable(Desk.Formats) ? format.DisplayName() : Texts.Of("studio.style.format.unavailable", format.DisplayName());

    private string Glyph(string glyph) => IsNarrow ? "" : glyph;

    private static string Points(int value) => Texts.Of("studio.value.points", value);

    private static string Percent(int value) => Texts.Of("studio.value.percent", value);
}
