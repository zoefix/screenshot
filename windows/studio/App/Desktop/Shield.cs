using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Screenshot.Studio.Desktop;

/// <summary>
/// Keeps the windows of this program out of captures while the user wants that. Menus, lists and tips are windows of their own, which are
/// covered as soon as they appear.
/// </summary>
internal static unsafe class Shield
{
    private const uint Visible = 0;
    private const uint ExcludedFromCapture = 0x11;
    private const uint WindowAppears = 0x8002;
    private const uint Root = 2;

    /// <summary>What captures may see at any time.</summary>
    private static readonly HashSet<nint> s_exposed = [];
    private static readonly HashSet<nint> s_windows = [];
    private static bool s_isWatching;
    private static bool s_isUp;

    /// <summary>Without this call nothing is ever covered, which is what the program needs that takes pictures of itself.</summary>
    public static void Watch()
    {
        s_isWatching = true;
        Win32.SetWinEventHook(WindowAppears, WindowAppears, 0, &OnAppearing, (uint)Environment.ProcessId, 0, 0);
    }

    /// <summary>Follows the setting. Counts at once, for the windows that are open as well.</summary>
    public static void Raise(bool isUp)
    {
        s_isUp = isUp && s_isWatching;
        foreach (var window in s_windows) Cover(window);
    }

    public static void Add(nint window)
    {
        s_windows.Add(window);
        Cover(window);
    }

    public static void Remove(nint window)
    {
        s_windows.Remove(window);
        s_exposed.Remove(window);
    }

    /// <summary>Lets captures see a window whatever the setting says, because it shows something to practise on.</summary>
    public static void Expose(nint window, bool isExposed)
    {
        if (isExposed ? s_exposed.Add(window) : s_exposed.Remove(window)) Cover(window);
    }

    private static void Cover(nint window)
    {
        var isCovered = s_isUp && !s_exposed.Contains(window);
        if (!Win32.SetWindowDisplayAffinity(window, isCovered ? ExcludedFromCapture : Visible) && s_windows.Contains(window))
        {
            Trouble.Note($"a window cannot be kept out of captures, error {Marshal.GetLastPInvokeError()}");
        }
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvStdcall) })]
    private static void OnAppearing(nint hook, uint happening, nint window, int part, int child, uint thread, uint time)
    {
        // Only a window itself, neither a part of it nor something inside of it.
        if (part == 0 && window != 0 && Win32.GetAncestor(window, Root) == window) Cover(window);
    }
}
