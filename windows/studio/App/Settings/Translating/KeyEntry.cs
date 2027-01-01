using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Translation;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>
/// The field for the key of a service, and the button that connects. Nobody gets to see what is in the field, and as soon as it was sent
/// there is nothing in it any more.
/// </summary>
internal sealed partial class KeyEntry : Compound, INamedControl
{
    /// <summary>Stands for a key that there is already.</summary>
    private const string Hidden = "••••••••••••••••";

    private readonly ModelSetup _setup;
    private readonly PasswordBox _field = new() { Width = 220, MaxLength = 8_000, PasswordRevealMode = PasswordRevealMode.Hidden };
    private readonly Button _connect;
    private readonly ProgressRing _ring = new() { Width = 20, Height = 20, MinWidth = 0, MinHeight = 0 };

    public KeyEntry(ModelSetup setup)
    {
        _setup = setup;
        _field.PasswordChanged += (_, _) => setup.TypedKey = _field.Password;
        _field.KeyDown += (_, args) =>
        {
            if (args.Key != VirtualKey.Enter || !setup.CanConnect) return;
            args.Handled = true;
            setup.Connect();
        };
        _connect = TextButton(T("translation.connect"), setup.Connect, "AccentButtonStyle");
        AutomationProperties.SetAccessibilityView(_ring, AccessibilityView.Raw);
        var parts = new FlowPanel();
        parts.Children.Add(_field);
        parts.Children.Add(_connect);
        // As high as its neighbours, so that it is in the middle.
        parts.Children.Add(new Border { Height = 32, Child = _ring });
        Content = parts;
    }

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetName(_field, name);
        AutomationProperties.SetHelpText(_field, description);
        AutomationProperties.SetHelpText(_connect, description);
    }

    /// <param name="hasField">There may be somebody who wants a key.</param>
    public void Show(bool hasField)
    {
        if (_field.Password != _setup.TypedKey) _field.Password = _setup.TypedKey;
        _field.PlaceholderText = _setup.KnowsKey ? Hidden : T("translation.key.prompt");
        _field.Visibility = hasField ? Visibility.Visible : Visibility.Collapsed;
        var isBusy = _setup.Phase == ModelPhase.Busy;
        _connect.IsEnabled = _setup.CanConnect;
        (_ring.IsActive, _ring.Visibility) = (isBusy, isBusy ? Visibility.Visible : Visibility.Collapsed);
    }
}
