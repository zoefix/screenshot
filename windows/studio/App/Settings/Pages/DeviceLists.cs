using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>The microphones and cameras to choose from. It takes a moment until they are known.</summary>
internal sealed class DeviceLists
{
    /// <summary>In points.</summary>
    private const double Widest = 320;

    private readonly Desk _desk;
    private readonly ChoiceList<NamedDevice> _microphones = new(device => device.Name);
    private readonly ChoiceList<NamedDevice> _cameras = new(device => device.Name);

    /// <summary>Null as long as nobody knows.</summary>
    private RecordingDevices? _connected;
    private bool _isLooking;

    public DeviceLists(Desk desk, Binder binder)
    {
        _desk = desk;
        // Some of them have very long names.
        (_microphones.Control.MaxWidth, _cameras.Control.MaxWidth) = (Widest, Widest);
        _microphones.Chosen += device => binder.Take(Key.Microphone, device.Id);
        _cameras.Chosen += device => binder.Take(Key.Camera, device.Id);
        binder.Follow(Show, Key.Microphone, Key.Camera);
    }

    public ComboBox Microphones => _microphones.Control;

    public ComboBox Cameras => _cameras.Control;

    /// <summary>Somebody may have connected something in the meantime.</summary>
    public async void Look()
    {
        if (_isLooking) return;
        _isLooking = true;
        using (PictureLoader.Expect()) _connected = await _desk.Movies.Devices();
        _isLooking = false;
        Show();
    }

    private void Show()
    {
        var connected = _connected ?? RecordingDevices.None;
        Fill(_microphones, connected.Microphones, _desk.Preferences.Get(Key.Microphone));
        Fill(_cameras, connected.Cameras, _desk.Preferences.Get(Key.Camera));
    }

    private void Fill(ChoiceList<NamedDevice> list, IReadOnlyList<NamedDevice> connected, string chosen)
    {
        var missing = _connected is null ? "…" : T("studio.recording.disconnected");
        var offered = RecordingDevices.Offered(connected, chosen, T("studio.recording.microphone.system"), missing);
        list.Show(offered, offered.First(device => device.Id == chosen));
    }
}
