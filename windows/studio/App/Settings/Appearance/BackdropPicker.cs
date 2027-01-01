using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.Windows.Storage.Pickers;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Shell;
using Windows.ApplicationModel.DataTransfer;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Appearance;

/// <summary>
/// Everything that can lie behind an image, as small samples, and after them what can be changed about the one that is chosen. A picture
/// can also be dropped here.
/// </summary>
internal sealed partial class BackdropPicker : Compound, INamedControl
{
    /// <summary>After this time nobody is going to say any more what has become of a picture.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromSeconds(30);

    private static readonly IReadOnlyList<BackdropChoice> s_choices = Choices.Backdrops.All;
    private static readonly int s_own = IndexOf(BackdropChoice.Picture);

    /// <summary>What Windows can read, as far as it has the parts for it.</summary>
    private static readonly string[] s_kinds =
        [".jpg", ".jpeg", ".png", ".webp", ".heic", ".heif", ".avif", ".bmp", ".gif", ".tif", ".tiff", ".jxr"];

    private readonly Desk _desk;
    private readonly WindowFrame _frame;
    private readonly ChoiceRow _row;
    private readonly Border _wallpaper = Swatches.Of("\uE7F4");
    private readonly Border _picture = Swatches.Of("\uE710");
    private readonly SolidColorBrush _solid = new();
    private readonly Button _color;
    private readonly Button _change;
    private readonly ColorPicker _palette = new()
    {
        IsAlphaEnabled = false, IsColorChannelTextInputVisible = false, IsMoreButtonVisible = false, IsHexInputVisible = true,
    };

    private readonly DispatcherQueueTimer _clock;

    /// <summary>The file whose picture is on the sample for the user's own.</summary>
    private string? _shown;

    /// <summary>
    /// The name of the picture that there was when the user has added another one, as long as nobody knows what becomes of it.
    /// </summary>
    private string? _before;

    /// <param name="isNarrow">There is not room for all samples in one row.</param>
    public BackdropPicker(Desk desk, WindowFrame frame, bool isNarrow)
    {
        (_desk, _frame) = (desk, frame);
        _row = new ChoiceRow { ColumnSpacing = 4, RowSpacing = 4, PerRow = isNarrow ? 4 : int.MaxValue };
        foreach (var choice in s_choices)
        {
            _row.Add(Sample(choice), Look("SwatchStyle"), T($"studio.backdrop.{Choices.Backdrops.Of(choice)}"));
        }
        _row.Chosen += Choose;
        _palette.ColorChanged += (_, args) =>
        {
            var color = new Rgb(args.NewColor.R, args.NewColor.G, args.NewColor.B);
            if (color != Shade) _desk.Preferences.Set(Key.BackdropColor, color.ToString());
        };
        _color = SignButton("\uE790", T("studio.backdrop.color"), () => { });
        _color.Flyout = new Flyout { Content = _palette, Placement = FlyoutPlacementMode.BottomEdgeAlignedRight };
        _change = SignButton("\uE70F", T("studio.picture.change"), Browse);

        _clock = DispatcherQueue.CreateTimer();
        (_clock.Interval, _clock.IsRepeating) = (s_patience, false);
        _clock.Tick += (_, _) => StopWaiting();

        var parts = new FlowPanel { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        parts.Children.Add(_row);
        parts.Children.Add(_color);
        parts.Children.Add(_change);
        parts.AllowDrop = true;
        parts.DragOver += OnDragOver;
        parts.Drop += OnDrop;
        Content = parts;

        desk.Failed += OnFailed;
        FillWallpaper();
    }

    private BackdropChoice Chosen => _desk.Preferences.Get(Key.Backdrop);

    /// <summary>The single color, whatever the setting says.</summary>
    private Rgb Shade => Backdrop.Of(BackdropChoice.Solid, _desk.Preferences.Get(Key.BackdropColor), null) is Backdrop.Colors colors
        ? colors.First
        : Backdrop.Missing;

    /// <summary>The file with the user's own picture, if there is one.</summary>
    private string? Own => PictureLoader.FileOf(new Backdrop.Picture(_desk.Preferences.Get(Key.BackdropPicture)), _desk.About);

    void INamedControl.Introduce(string name, string description) => ((INamedControl)_row).Introduce(name, description);

    /// <summary>The page does not show any more.</summary>
    public void Leave()
    {
        _desk.Failed -= OnFailed;
        _clock.Stop();
    }

    /// <summary>One of the settings about the backdrop has changed.</summary>
    public void Show()
    {
        if (_before is { } before && before != _desk.Preferences.Get(Key.BackdropPicture)) StopWaiting();
        _row.Index = IndexOf(Chosen);
        _solid.Color = _palette.Color = Swatches.ColorOf(Shade);
        _color.Visibility = Chosen == BackdropChoice.Solid ? Visibility.Visible : Visibility.Collapsed;
        _change.Visibility = Chosen == BackdropChoice.Picture ? Visibility.Visible : Visibility.Collapsed;
        FillPicture();
    }

    private static int IndexOf(BackdropChoice choice) => s_choices.TakeWhile(one => one != choice).Count();

    private Border Sample(BackdropChoice choice)
    {
        switch (choice)
        {
            case BackdropChoice.Wallpaper: return _wallpaper;
            case BackdropChoice.Picture: return _picture;
            case BackdropChoice.Solid: return new Border { Style = Look("SampleOutlineStyle"), Background = _solid };
            default: return Swatches.Of((Backdrop.Colors)Backdrop.Of(choice, null, null));
        }
    }

    private void Choose(int index)
    {
        if (index == s_own && Own is null)
        {
            // There is nothing to choose yet, only something to add.
            _row.Index = IndexOf(Chosen);
            Browse();
            return;
        }
        _desk.Preferences.Set(Key.Backdrop, s_choices[index]);
    }

    // Samples that are pictures

    private async void FillWallpaper()
    {
        if (PictureLoader.FileOf(new Backdrop.Wallpaper(), _desk.About) is not { } file) return;
        if (await Swatches.Picture(file) is { } brush) (_wallpaper.Background, _wallpaper.Child) = (brush, null);
    }

    private async void FillPicture()
    {
        var file = Own;
        _row.MakeDoor(s_own, file is null);
        AutomationProperties.SetName(_row.Buttons[s_own], T(file is null ? "studio.picture.add" : "studio.backdrop.picture"));
        ToolTipService.SetToolTip(_row.Buttons[s_own], T(file is null ? "studio.picture.add" : "studio.backdrop.picture"));
        if (_before is not null)
        {
            _picture.Child = new ProgressRing { Width = 16, Height = 16, MinWidth = 0, MinHeight = 0 };
            return;
        }
        if (file is not null && file == _shown) return;
        _shown = file;
        var brush = file is null ? null : await Swatches.Picture(file);
        // Another one may have come in the meantime.
        if (_shown != file || _before is not null) return;
        _picture.Background = brush;
        _picture.Child = brush is null ? Sign(file is null ? "\uE710" : "\uE8B9", "SmallSignStyle") : null;
    }

    // Another picture

    private async void Browse()
    {
        try
        {
            var picker = new FileOpenPicker(_frame.Window.AppWindow.Id)
            {
                Title = T("studio.picture.message"), CommitButtonText = T("studio.picture.use"),
                SuggestedStartLocation = PickerLocationId.PicturesLibrary, ViewMode = PickerViewMode.Thumbnail,
            };
            foreach (var kind in s_kinds) picker.FileTypeFilter.Add(kind);
            if (await picker.PickSingleFileAsync() is { Path: { Length: > 0 } file }) Take(file);
        }
        // The backdrop stays the one that it was, and everybody can see that.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }

    /// <summary>The other program makes a backdrop of it, and it is the only one that knows whether that is possible.</summary>
    private void Take(string file)
    {
        _before = _desk.Preferences.Get(Key.BackdropPicture);
        _desk.Send(new FromStudio.AddBackdrop(file));
        _clock.Start();
        FillPicture();
    }

    private void StopWaiting()
    {
        if (_before is null) return;
        (_before, _shown) = (null, null);
        _clock.Stop();
        FillPicture();
    }

    private void OnFailed(string text) => StopWaiting();

    private void OnDragOver(object sender, DragEventArgs args)
    {
        if (!args.DataView.Contains(StandardDataFormats.StorageItems)) return;
        args.AcceptedOperation = DataPackageOperation.Copy;
        args.DragUIOverride.Caption = T("studio.picture.use");
    }

    private async void OnDrop(object sender, DragEventArgs args)
    {
        if (!args.DataView.Contains(StandardDataFormats.StorageItems)) return;
        var deferral = args.GetDeferral();
        try
        {
            var items = await args.DataView.GetStorageItemsAsync();
            // Something from the inside of another program may have no file.
            if (items.FirstOrDefault(item => File.Exists(item.Path)) is { } file) Take(file.Path);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        finally
        {
            deferral.Complete();
        }
    }
}
