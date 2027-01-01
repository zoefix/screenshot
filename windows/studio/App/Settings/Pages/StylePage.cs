using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Appearance;
using Screenshot.Studio.Shell;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>How finished images look. The preview stays in sight while everything else scrolls.</summary>
internal sealed partial class StylePage : LookPage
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

    private (PhotoKey Key, Photo? Photo)? _loaded;
    private PhotoKey? _loading;
    private bool _isWaiting;
    private bool _glides;

    public StylePage(Desk desk, WindowFrame frame)
        : base(desk, frame)
    {
        _low = Part();
        var styles = Binder.Segments(Key.Style, Choices.Styles.All, style => T(Catalogue.StyleText(style)));
        Presets = new PresetButton(Preferences, () => ImageStyle, style => Preferences.Set(Key.Style, style));
        var choices = new FlowPanel { Spacing = 12 };
        choices.Children.Add(styles);
        choices.Children.Add(Presets.Control);
        ((INamedControl)styles).Introduce(T("studio.style.style"), "");
        var card = Card("studio.style.style", "", choices);
        Register("studio.presets", card);
        FollowStyle(() => card.Description = T($"{Catalogue.StyleText(ImageStyle)}.note"));
        _low.Children.Remove(card);
        _stage = Column(4, _preview, card);
        Head.Children.Add(_stage);

        AddShape();
        AddBackdrop();
        AddFormat();

        Binder.Follow(ShowStyle, Key.Style);
        Binder.Follow(
            () => Refresh(glides: true), Key.Style, Key.FollowSystemCorners, Key.Shadow, Key.Backdrop, Key.BackdropPicture, Key.Ratio);
        // Whoever drags a slider wants to see at once what it does.
        Binder.Follow(
            () => Refresh(glides: false), Key.CornerRadius, Key.ShadowRoom, Key.BackdropColor, Key.BackdropPadding, Key.Watermark);
        _preview.Loaded += (_, _) => ShowLook(glides: false);
    }

    internal PresetButton Presets { get; }

    protected override OutputStyle ImageStyle => Preferences.Get(Key.Style);

    internal override void Fit(double margin, double height)
    {
        var isPinned = height >= Roomy;
        _preview.Height = isPinned ? Math.Clamp(Math.Round(height * 0.4), 200, 320) : 190;
        var (from, to) = isPinned ? (_low, Head) : (Head, _low);
        if (from.Children.Remove(_stage)) to.Children.Insert(0, _stage);
        base.Fit(margin, height);
    }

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
}
