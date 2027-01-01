using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>A switch with its state in words before it, as in the settings of Windows.</summary>
internal sealed partial class SettingSwitch : Compound, INamedControl
{
    private readonly TextBlock _state = Words("");
    private readonly ToggleSwitch _switch;

    public SettingSwitch()
    {
        AutomationProperties.SetAccessibilityView(_state, AccessibilityView.Raw);
        _state.VerticalAlignment = VerticalAlignment.Center;
        // The margin takes back the room that is meant for a text after the switch.
        _switch = new ToggleSwitch { MinWidth = 0, Margin = new Thickness(0, 0, -12, 0), OnContent = "", OffContent = "" };
        _switch.Toggled += (_, _) =>
        {
            Describe();
            Changed?.Invoke();
        };
        Describe();
        Content = Row(12, _state, _switch);
    }

    internal event Action? Changed;

    internal bool IsOn
    {
        get => _switch.IsOn;
        set => _switch.IsOn = value;
    }

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetName(_switch, name);
        AutomationProperties.SetHelpText(_switch, description);
    }

    private void Describe() => _state.Text = T(_switch.IsOn ? "studio.switch.on" : "studio.switch.off");
}
