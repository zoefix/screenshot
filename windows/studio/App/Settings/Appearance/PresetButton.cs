using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Appearance;

/// <summary>The looks that the user has kept: to choose one, to keep the current one, and to get rid of them.</summary>
internal sealed class PresetButton
{
    private readonly PreferenceModel _preferences;
    private readonly Func<OutputStyle> _style;
    private readonly Action<OutputStyle> _choose;
    private readonly MenuFlyout _menu = new() { Placement = FlyoutPlacementMode.BottomEdgeAlignedRight };

    /// <param name="style">That of the images that this is about.</param>
    /// <param name="choose">Gives them another one. Everything else about a look is in the settings.</param>
    public PresetButton(PreferenceModel preferences, Func<OutputStyle> style, Action<OutputStyle> choose)
    {
        (_preferences, _style, _choose) = (preferences, style, choose);
        // The items are made when the menu opens, so they are always right.
        _menu.Opening += (_, _) => Fill();
        Control = new DropDownButton { Content = T("studio.presets"), Flyout = _menu };
    }

    public DropDownButton Control { get; }

    /// <summary>As if somebody had pressed the button.</summary>
    public void Open()
    {
        Control.UpdateLayout();
        _menu.ShowAt(Control);
    }

    /// <summary>Asks for a name for the current look.</summary>
    public async void Keep()
    {
        var free = StylePresets.Of(_preferences).FreeName(number => Texts.Of("studio.presets.name.usual", number));
        var field = new TextBox { Text = free, PlaceholderText = T("studio.presets.name.prompt"), MaxLength = StylePresets.LongestName };
        AutomationProperties.SetName(field, T("studio.presets.name.prompt"));
        field.Loaded += (_, _) => field.SelectAll();
        var content = Column(12, Words(T("studio.presets.name.note")), field);
        if (!await Dialogs.Ask(Control, T("studio.presets.name"), content, T("action.save"), isHarmless: true)) return;
        // What there is by now, because the question may have been open for long.
        var presets = StylePresets.Of(_preferences);
        var name = StylePresets.Cleaned(field.Text);
        presets.Keep(new StylePreset(name.Length > 0 ? name : free, _style(), StyleSettings.Of(_preferences)));
        presets.StoreIn(_preferences);
    }

    private void Fill()
    {
        var presets = StylePresets.Of(_preferences);
        var look = OutputLook.Of(StyleSettings.Of(_preferences), _style());
        _menu.Items.Clear();
        foreach (var preset in presets.All)
        {
            var item = new ToggleMenuFlyoutItem { Text = preset.Name, IsChecked = preset.Look == look };
            item.Click += (_, _) => Choose(preset);
            _menu.Items.Add(item);
        }
        if (presets.All.Count > 0) _menu.Items.Add(new MenuFlyoutSeparator());

        var keep = new MenuFlyoutItem { Text = T("studio.presets.save"), IsEnabled = !presets.IsFull };
        keep.Click += (_, _) => Keep();
        _menu.Items.Add(keep);
        if (presets.IsFull)
        {
            _menu.Items.Add(new MenuFlyoutItem { Text = Texts.Of("studio.presets.full", StylePresets.Limit), IsEnabled = false });
        }
        if (presets.All.Count == 0) return;
        var doomed = new MenuFlyoutSubItem { Text = T("history.delete") };
        foreach (var preset in presets.All)
        {
            var item = new MenuFlyoutItem { Text = preset.Name };
            item.Click += (_, _) => Remove(preset.Name);
            doomed.Items.Add(item);
        }
        _menu.Items.Add(doomed);
    }

    private void Choose(StylePreset preset)
    {
        preset.Settings.StoreIn(_preferences);
        _choose(preset.Style);
    }

    private async void Remove(string name)
    {
        var title = Texts.Of("studio.presets.delete", name);
        if (!await Dialogs.Ask(Control, title, Words(T("studio.presets.delete.note")), T("history.delete"), isHarmless: false)) return;
        var presets = StylePresets.Of(_preferences);
        presets.Remove(name);
        presets.StoreIn(_preferences);
    }
}
