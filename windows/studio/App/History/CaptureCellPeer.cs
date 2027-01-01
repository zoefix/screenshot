using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Media;

namespace Screenshot.Studio.History;

/// <summary>What somebody asks of a capture without a mouse or a keyboard.</summary>
internal enum CellRequest
{
    Open,
    Select,
    Add,
    Remove,
}

/// <summary>Tells screen readers about a capture, and does for them what a mouse does.</summary>
internal sealed partial class CaptureCellPeer : FrameworkElementAutomationPeer, IInvokeProvider, ISelectionItemProvider
{
    private readonly CaptureCell _cell;

    public CaptureCellPeer(CaptureCell cell)
        : base(cell) => _cell = cell;

    public bool IsSelected => _cell.IsSelected;

    /// <summary>The list that it is in.</summary>
    public IRawElementProviderSimple SelectionContainer =>
        VisualTreeHelper.GetParent(_cell) is CapturePanel panel ? ProviderFromPeer(CreatePeerForElement(panel)) : null!;

    public void Invoke() => _cell.Ask(CellRequest.Open);

    public void Select() => _cell.Ask(CellRequest.Select);

    public void AddToSelection() => _cell.Ask(CellRequest.Add);

    public void RemoveFromSelection() => _cell.Ask(CellRequest.Remove);

    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.ListItem;

    protected override string GetClassNameCore() => nameof(CaptureCell);

    protected override string GetNameCore() => _cell.Spoken;

    protected override object? GetPatternCore(PatternInterface patternInterface) =>
        patternInterface is PatternInterface.Invoke or PatternInterface.SelectionItem ? this : base.GetPatternCore(patternInterface);
}
