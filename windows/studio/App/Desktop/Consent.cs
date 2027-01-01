using Microsoft.Win32;

namespace Screenshot.Studio.Desktop;

/// <summary>Whether the settings of Windows let programs use the microphone and the camera, and the way to change that.</summary>
internal sealed class Consent
{
    private const string Store = @"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

    private readonly string _name;

    private Consent(string name) => _name = name;

    public static Consent Microphone { get; } = new("microphone");

    public static Consent Camera { get; } = new("webcam");

    /// <summary>For the whole computer, for everything that this user starts, or for all programs that are not from the store.</summary>
    public bool IsDenied =>
        Says(Registry.LocalMachine, "") || Says(Registry.CurrentUser, "") || Says(Registry.CurrentUser, @"\NonPackaged");

    /// <summary>Opens the page of Windows.</summary>
    public void OpenSettings() => Computer.Open($"ms-settings:privacy-{_name}");

    /// <summary>Whether it says no. What nobody has ever decided is allowed.</summary>
    private bool Says(RegistryKey root, string group)
    {
        try
        {
            using var key = root.OpenSubKey($@"{Store}\{_name}{group}");
            return key?.GetValue("Value") is "Deny";
        }
        catch (Exception error) when (error is System.Security.SecurityException or UnauthorizedAccessException or IOException)
        {
            Trouble.Note(error);
            return false;
        }
    }
}
