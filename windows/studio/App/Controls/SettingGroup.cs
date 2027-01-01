using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>A card with more cards in it, which show on request.</summary>
internal sealed class SettingGroup
{
    private readonly StackPanel _rows = Column(0);

    /// <param name="header">What the group is about, and perhaps the most important of its settings.</param>
    public SettingGroup(SettingCard header)
    {
        header.Style = Look("GroupHeaderStyle");
        Header = header;
        Expander = new Expander { Style = Look("GroupStyle"), Header = header, Content = _rows };
        AutomationProperties.SetName(Expander, header.Header);
    }

    public SettingCard Header { get; }

    public Expander Expander { get; }

    public void Add(SettingCard row)
    {
        row.Style = Look("GroupRowStyle");
        // The header has a line below it already.
        if (_rows.Children.Count == 0) row.BorderThickness = new Thickness(0);
        _rows.Children.Add(row);
    }

    /// <summary>Something that is no setting. Its words begin where those of the others do.</summary>
    public void Add(FrameworkElement content)
    {
        content.Margin = new Thickness(56, 12, 16, 16);
        _rows.Children.Add(content);
    }

    /// <summary>
    /// Some of the settings show now, and others do not. The first one needs no line above it, because the header has one below it.
    /// </summary>
    /// <returns>Whether there are any.</returns>
    public bool Tidy()
    {
        var shown = _rows.Children.OfType<SettingCard>().Where(row => row.Visibility == Visibility.Visible).ToList();
        foreach (var row in shown) row.BorderThickness = new Thickness(0, row == shown[0] ? 0 : 1, 0, 0);
        return shown.Count > 0;
    }

    /// <summary>A row that is no setting: something that stands for it, what it is, and what can be done with it.</summary>
    /// <param name="icon">As wide as the signs of the cards, or nothing.</param>
    public static Border Line(FrameworkElement icon, FrameworkElement words, FrameworkElement control)
    {
        var line = new Grid { ColumnSpacing = 18 };
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(20) });
        line.ColumnDefinitions.Add(new ColumnDefinition());
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        FrameworkElement[] parts = [icon, words, control];
        for (var index = 0; index < parts.Length; index++)
        {
            parts[index].VerticalAlignment = VerticalAlignment.Center;
            line.Children.Add(parts[index]);
            Grid.SetColumn(parts[index], index);
        }
        return new Border { Style = Look("GroupLineStyle"), Child = line };
    }

    /// <summary>These rows and no others. They have their margins already.</summary>
    public void Fill(IReadOnlyList<FrameworkElement> rows)
    {
        _rows.Children.Clear();
        foreach (var row in rows) _rows.Children.Add(row);
    }
}
