using Microsoft.UI.Xaml.Automation.Peers;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>Tells screen readers that there is something to draw on. What the keys do there is in the help text.</summary>
internal sealed partial class EditorCanvasPeer(EditorCanvas canvas) : FrameworkElementAutomationPeer(canvas)
{
    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Custom;

    protected override string GetLocalizedControlTypeCore() => T("editor.title");

    protected override string GetClassNameCore() => nameof(EditorCanvas);

    protected override bool IsControlElementCore() => true;

    protected override bool IsContentElementCore() => true;
}
