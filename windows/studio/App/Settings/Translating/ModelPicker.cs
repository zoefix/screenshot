using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Screenshot.Studio.Translation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>Looks like a list that opens on request, but there may be hundreds of models in it.</summary>
internal sealed class ModelPicker
{
    /// <summary>In points. A longer name takes two lines.</summary>
    private const double Widest = 300;

    private readonly TextBlock _name = Words("");
    private readonly Flyout _flyout;

    public ModelPicker(ModelSetup setup)
    {
        Browser = new ModelBrowser(setup);
        _flyout = new Flyout
        {
            Content = Browser, Placement = FlyoutPlacementMode.BottomEdgeAlignedRight, FlyoutPresenterStyle = Look("ListFlyoutStyle"),
            // In a low window it may be higher than that.
            ShouldConstrainToRootBounds = false,
        };
        _flyout.Opening += (_, _) => Browser.Begin();
        _flyout.Opened += (_, _) => Browser.Settle();
        _flyout.Closed += (_, _) => Browser.End();
        Browser.Done += _flyout.Hide;
        _name.MaxWidth = Widest;
        Control = new DropDownButton
        {
            Content = _name, Flyout = _flyout, MinWidth = 180, HorizontalContentAlignment = HorizontalAlignment.Left,
        };
    }

    public DropDownButton Control { get; }

    /// <summary>What is in the list.</summary>
    internal ModelBrowser Browser { get; }

    public void Show(ModelChoice chosen)
    {
        _name.Text = chosen.IsNone ? T("translation.model.none") : chosen.Name;
        AutomationProperties.SetName(Control, $"{T("translation.model")}: {_name.Text}");
    }

    /// <summary>As if somebody had pressed the button.</summary>
    internal void Open()
    {
        Control.UpdateLayout();
        _flyout.ShowAt(Control);
    }
}
