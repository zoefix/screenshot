using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;

namespace Screenshot.Studio.Reading;

/// <summary>Tells screen readers what is written in a picture.</summary>
internal sealed partial class PictureTextLayerPeer : FrameworkElementAutomationPeer, IValueProvider
{
    private readonly PictureTextLayer _layer;

    public PictureTextLayerPeer(PictureTextLayer layer)
        : base(layer) => _layer = layer;

    public bool IsReadOnly => true;

    public string Value => _layer.Text;

    public void SetValue(string value) => throw new InvalidOperationException("Nobody can write into a picture.");

    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Document;

    protected override string GetClassNameCore() => nameof(PictureTextLayer);

    /// <summary>Without a text there is only the picture.</summary>
    protected override bool IsContentElementCore() => _layer.Text.Length > 0;

    protected override object? GetPatternCore(PatternInterface patternInterface) =>
        patternInterface == PatternInterface.Value ? this : base.GetPatternCore(patternInterface);
}
