using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

/// <summary>What happens when somebody presses the hot key, and that nothing leaves the computer.</summary>
internal sealed partial class WelcomePage : GuidePage
{
    /// <summary>In points: with less than this the steps are below each other.</summary>
    private const double Roomy = 520;

    private static readonly (string Name, string Glyph)[] s_steps = [("press", "\uE765"), ("select", "\uF407"), ("paste", "\uE77F")];

    private readonly Grid _tiles = new() { ColumnSpacing = 12, RowSpacing = 8 };
    private bool? _isWide;

    public WelcomePage(Desk desk)
        : base(desk, Emblem(88))
    {
        Heading = T("studio.onboarding.window");
        Text = T("studio.welcome.text");
        foreach (var (name, glyph) in s_steps) _tiles.Children.Add(Tile(name, glyph));
        _tiles.SizeChanged += (_, args) => Arrange(args.NewSize.Width >= Roomy);
        Arrange(isWide: true);
        Add(_tiles);

        var promise = Words(T("studio.welcome.private"), "ReadingStyle");
        var row = new Grid { ColumnSpacing = 8, HorizontalAlignment = HorizontalAlignment.Center };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition());
        var padlock = Sign("\uE72E");
        padlock.FontSize = 16;
        row.Children.Add(padlock);
        row.Children.Add(promise);
        Grid.SetColumn(promise, 1);
        Add(row);
    }

    private static Border Tile(string name, string glyph)
    {
        var tile = new Grid();
        tile.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        tile.ColumnDefinitions.Add(new ColumnDefinition());
        tile.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        tile.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        tile.Children.Add(SignTile(glyph));
        tile.Children.Add(Column(
            4, Words(T($"studio.welcome.{name}"), "StrongStyle"), Words(T($"studio.welcome.{name}.note"), "NoteStyle")));
        return new Border { Style = Look("TileStyle"), Child = tile };
    }

    /// <summary>Next to each other with the sign above the words, or below each other with the sign before them.</summary>
    private void Arrange(bool isWide)
    {
        if (isWide == _isWide) return;
        _isWide = isWide;
        _tiles.ColumnDefinitions.Clear();
        _tiles.RowDefinitions.Clear();
        for (var index = 0; index < _tiles.Children.Count; index++)
        {
            var border = (Border)_tiles.Children[index];
            if (isWide) _tiles.ColumnDefinitions.Add(new ColumnDefinition());
            else _tiles.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            Grid.SetColumn(border, isWide ? index : 0);
            Grid.SetRow(border, isWide ? 0 : index);

            var tile = (Grid)border.Child;
            (tile.ColumnSpacing, tile.RowSpacing) = isWide ? (0, 12) : (16, 0);
            var (sign, words) = ((FrameworkElement)tile.Children[0], (FrameworkElement)tile.Children[1]);
            sign.HorizontalAlignment = HorizontalAlignment.Left;
            sign.VerticalAlignment = VerticalAlignment.Top;
            Grid.SetRow(words, isWide ? 1 : 0);
            Grid.SetColumn(words, isWide ? 0 : 1);
            Grid.SetColumnSpan(words, isWide ? 2 : 1);
            words.VerticalAlignment = isWide ? VerticalAlignment.Top : VerticalAlignment.Center;
        }
    }
}
