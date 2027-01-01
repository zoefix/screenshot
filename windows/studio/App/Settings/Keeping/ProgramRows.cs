using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.Windows.Storage.Pickers;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Keeping;

/// <summary>The programs whose captures are not kept, and the ways to add one: from those that are open, and from a file.</summary>
internal sealed class ProgramRows
{
    /// <summary>In points, like the signs of the cards.</summary>
    private const double IconSide = 20;

    private readonly Desk _desk;
    private readonly WindowFrame _frame;
    private readonly MenuFlyout _menu = new() { Placement = FlyoutPlacementMode.BottomEdgeAlignedRight };
    private SettingGroup? _group;
    private IReadOnlyList<InstalledProgram> _running = [];

    public ProgramRows(Desk desk, WindowFrame frame)
    {
        (_desk, _frame) = (desk, frame);
        _menu.Opening += (_, _) => Fill();
        Button = new DropDownButton { Content = T("history.pane.excluded.add"), Flyout = _menu };
    }

    /// <summary>Adds one.</summary>
    public DropDownButton Button { get; }

    private ExcludedPrograms List => new(_desk.Preferences.Get(Key.HistoryExcludedApps));

    /// <summary>From now on the rows are in this group.</summary>
    public void Connect(SettingGroup group, Binder binder)
    {
        _group = group;
        binder.Follow(Show, Key.HistoryExcludedApps);
    }

    /// <summary>Finds out which programs are open. Whoever misses one in the menu opens it and comes back.</summary>
    public async void Look()
    {
        try
        {
            _running = await Task.Run(Programs.Running);
        }
        // There is still the way through a file.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }

    // The programs that are left out

    private void Show()
    {
        var identifiers = List.Identifiers;
        if (identifiers.Count > 0)
        {
            _group!.Fill([.. identifiers.Select(Row)]);
            return;
        }
        var none = Words(T("history.pane.excluded.none"), "ReadingStyle");
        none.Margin = new Thickness(56, 14, 16, 16);
        _group!.Fill([none]);
    }

    private FrameworkElement Row(string identifier)
    {
        var icon = new Border { Width = IconSide, Height = IconSide, Child = Sign("\uECAA"), VerticalAlignment = VerticalAlignment.Center };
        var name = Words(identifier);
        name.VerticalAlignment = VerticalAlignment.Center;
        var remove = SignButton("\uE711", "", () => Change(list => list.Remove(identifier)));
        var line = new Grid { ColumnSpacing = 18 };
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        line.ColumnDefinitions.Add(new ColumnDefinition());
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        FrameworkElement[] parts = [icon, name, remove];
        for (var index = 0; index < parts.Length; index++)
        {
            line.Children.Add(parts[index]);
            Grid.SetColumn(parts[index], index);
        }
        ToolTipService.SetToolTip(name, identifier);
        Introduce(identifier);
        Complete();
        return new Border { Style = Controls.Parts.Look("GroupLineStyle"), Child = line };

        void Introduce(string called)
        {
            name.Text = called;
            var task = Texts.Of("history.pane.excluded.remove", called);
            AutomationProperties.SetName(remove, task);
            ToolTipService.SetToolTip(remove, task);
        }

        // Its name and its icon come from files, and for those nobody should have to wait.
        async void Complete()
        {
            using var busy = PictureLoader.Expect();
            try
            {
                var program = await Task.Run(() => Programs.Find(identifier));
                Introduce(program.Name);
                if (await Programs.Icon(program, IconPixels) is not { } picture) return;
                var image = new Image { Source = picture };
                AutomationProperties.SetAccessibilityView(image, AccessibilityView.Raw);
                icon.Child = image;
            }
            // It keeps its identifier.
            catch (Exception error)
            {
                Trouble.Note(error);
            }
        }
    }

    /// <summary>Sharp on every screen that there is.</summary>
    private int IconPixels => (int)Math.Ceiling(IconSide * Math.Max(_frame.Root.XamlRoot?.RasterizationScale ?? 1, 1.5));

    private void Change(Action<ExcludedPrograms> work)
    {
        var list = List;
        work(list);
        _desk.Preferences.Set(Key.HistoryExcludedApps, list.Text);
    }

    // Another one

    private void Fill()
    {
        _menu.Items.Clear();
        var list = List;
        foreach (var program in _running.Where(program => !list.Contains(program.Id)))
        {
            var item = new MenuFlyoutItem { Text = program.Name };
            item.Click += (_, _) => Change(programs => programs.Add(program.Id));
            _menu.Items.Add(item);
            Decorate(item, program);
        }
        if (_menu.Items.Count > 0) _menu.Items.Add(new MenuFlyoutSeparator());
        var choose = new MenuFlyoutItem { Text = T("history.pane.excluded.choose"), Icon = new FontIcon { Glyph = "\uE838" } };
        choose.Click += (_, _) => Choose();
        _menu.Items.Add(choose);
    }

    private async void Decorate(MenuFlyoutItem item, InstalledProgram program)
    {
        // Until then the names are where they stay.
        item.Icon = new FontIcon { Glyph = "\uECAA" };
        if (await Programs.Icon(program, IconPixels) is { } picture) item.Icon = new ImageIcon { Source = picture };
    }

    private async void Choose()
    {
        try
        {
            var picker = new FileOpenPicker(_frame.Window.AppWindow.Id)
            {
                Title = T("history.pane.excluded.message"), CommitButtonText = T("history.pane.excluded.add.confirm"),
                SuggestedStartFolder = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), ViewMode = PickerViewMode.List,
            };
            picker.FileTypeFilter.Add(".exe");
            var files = await picker.PickMultipleFilesAsync();
            Change(list =>
            {
                foreach (var file in files)
                {
                    if (ExcludedPrograms.IdentifierOf(file.Path) is { } identifier) list.Add(identifier);
                }
            });
        }
        // The list stays as it was, and everybody can see that.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }
}
