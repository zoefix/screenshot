using Microsoft.UI.Xaml.Controls;

namespace Screenshot.Studio.Controls;

/// <summary>Several parts that make one thing. Only the parts can have the keyboard.</summary>
internal abstract partial class Compound : UserControl
{
    protected Compound() => IsTabStop = false;
}
