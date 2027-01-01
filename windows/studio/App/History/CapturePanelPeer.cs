using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;

namespace Screenshot.Studio.History;

/// <summary>Tells screen readers that all captures are one list, and which of them are selected.</summary>
internal sealed partial class CapturePanelPeer : FrameworkElementAutomationPeer, ISelectionProvider
{
    private readonly CapturePanel _panel;

    public CapturePanelPeer(CapturePanel panel)
        : base(panel) => _panel = panel;

    public bool CanSelectMultiple => true;

    public bool IsSelectionRequired => false;

    /// <summary>Those near what can be seen. The others are not there, so nobody can speak for them.</summary>
    public IRawElementProviderSimple[] GetSelection()
    {
        var chosen = _panel.Cells.Where(cell => cell.IsSelected).OrderBy(cell => cell.Place);
        return [.. chosen.Select(cell => ProviderFromPeer(CreatePeerForElement(cell)))];
    }

    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.List;

    protected override string GetClassNameCore() => nameof(CapturePanel);

    protected override object? GetPatternCore(PatternInterface patternInterface) =>
        patternInterface == PatternInterface.Selection ? this : base.GetPatternCore(patternInterface);
}
