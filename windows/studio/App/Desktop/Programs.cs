using System.Diagnostics;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.Win32;
using Screenshot.Studio.History;
using Windows.ApplicationModel;
using Windows.Foundation;
using Windows.Management.Deployment;
using Windows.Storage;
using Windows.Storage.FileProperties;
using Windows.Storage.Streams;

namespace Screenshot.Studio.Desktop;

/// <summary>A program the way the user knows it.</summary>
/// <param name="Id">
/// What the list of programs calls it whose captures are not kept: the package family of a packaged app, or the file name in lower case.
/// The other program finds it in the same way (windows/screenshot/src/source.rs).
/// </param>
/// <param name="Path">Of its file. Null for a packaged app, and when nobody knows.</param>
internal sealed record InstalledProgram(string Id, string Name, string? Path);

/// <summary>The programs on this computer, as far as somebody wants to know something about them.</summary>
internal static class Programs
{
    private const uint MayLook = 0x1000;
    private const int NoPackage = 15700;
    private const uint Cloaked = 14;
    private const int ExtendedStyle = -20;
    private const long ToolWindow = 0x80;
    private const string FrameHost = "ApplicationFrameHost.exe";
    private const string AppPaths = @"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";

    /// <summary>Theirs are in no capture anyway.</summary>
    private static readonly string[] s_own = ["screenshot.exe", "screenshot studio.exe"];

    /// <summary>Those with windows, by name. Takes a moment, so nobody should wait for it.</summary>
    public static unsafe IReadOnlyList<InstalledProgram> Running()
    {
        List<nint> windows = [];
        var list = GCHandle.Alloc(windows);
        try
        {
            Win32.EnumWindows(&Note, GCHandle.ToIntPtr(list));
        }
        finally
        {
            list.Free();
        }
        var found = windows.Where(IsForPeople).Select(Of).OfType<InstalledProgram>();
        return
        [
            .. found.DistinctBy(program => program.Id, StringComparer.OrdinalIgnoreCase).Where(program => !s_own.Contains(program.Id))
                .OrderBy(program => program.Name, StringComparer.CurrentCultureIgnoreCase),
        ];
    }

    /// <summary>A program in a file that somebody has chosen.</summary>
    public static InstalledProgram? At(string path) =>
        ExcludedPrograms.IdentifierOf(path) is { } id ? new InstalledProgram(id, NameOf(path) ?? id, path) : null;

    /// <summary>A program that may not be running, or not even there any more. Then it keeps at least its identifier.</summary>
    public static InstalledProgram Find(string id)
    {
        if (id.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
        {
            var path = Registered(id);
            return new InstalledProgram(id, (path is null ? null : NameOf(path)) ?? id, path);
        }
        return new InstalledProgram(id, PackageOf(id)?.DisplayName is { Length: > 0 } name ? name : id, null);
    }

    /// <summary>Its icon, or null when it has none.</summary>
    /// <param name="side">In pixels.</param>
    public static async Task<ImageSource?> Icon(InstalledProgram program, int side)
    {
        try
        {
            using var stream = await Open(program, side);
            if (stream is null) return null;
            var picture = new BitmapImage();
            await picture.SetSourceAsync(stream);
            return picture;
        }
        // There is a sign that takes its place.
        catch (Exception error)
        {
            Trouble.Note(error);
            return null;
        }
    }

    private static async Task<IRandomAccessStream?> Open(InstalledProgram program, int side)
    {
        if (program.Path is { } path)
        {
            var file = await StorageFile.GetFileFromPathAsync(path);
            return await file.GetThumbnailAsync(ThumbnailMode.SingleItem, (uint)side);
        }
        if (PackageOf(program.Id)?.GetLogoAsRandomAccessStreamReference(new Size(side, side)) is not { } logo) return null;
        return await logo.OpenReadAsync();
    }

    private static InstalledProgram? Of(nint window)
    {
        var path = Look(window, PathOf);
        if (path is null) return null;
        if (Path.GetFileName(path).Equals(FrameHost, StringComparison.OrdinalIgnoreCase))
        {
            // The app itself lies within the frame that the system has drawn for it.
            var inner = Win32.FindWindowEx(window, 0, "Windows.UI.Core.CoreWindow", null);
            return inner == 0 || Look(inner, FamilyOf) is not { } app ? null : Find(app);
        }
        return Look(window, FamilyOf) is { } family ? Find(family) : At(path);
    }

    private static Package? PackageOf(string family)
    {
        try
        {
            // Without a name it is about the user who asks, which needs no special rights.
            return new PackageManager().FindPackagesForUser("", family).FirstOrDefault();
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            return null;
        }
    }

    /// <summary>What a program calls itself, such as "Google Chrome" instead of "chrome.exe".</summary>
    private static string? NameOf(string path)
    {
        try
        {
            var name = FileVersionInfo.GetVersionInfo(path).FileDescription?.Trim();
            return string.IsNullOrEmpty(name) ? null : name;
        }
        catch (FileNotFoundException)
        {
            return null;
        }
    }

    /// <summary>Where the installer of a program has said that it is.</summary>
    private static string? Registered(string name)
    {
        // It becomes part of a path in the registry.
        if (name.AsSpan().ContainsAny('\\', '/')) return null;
        foreach (var root in new[] { Registry.CurrentUser, Registry.LocalMachine })
        {
            using var key = root.OpenSubKey($@"{AppPaths}\{name}");
            if (key?.GetValue(null) is string path && File.Exists(path.Trim('"'))) return path.Trim('"');
        }
        return null;
    }

    private static unsafe bool IsForPeople(nint window)
    {
        uint cloaked = 0;
        Win32.DwmGetWindowAttribute(window, Cloaked, (Win32.Edges*)&cloaked, sizeof(uint));
        return Win32.IsWindowVisible(window) && cloaked == 0 && Win32.GetWindowTextLength(window) > 0
            && (Win32.GetWindowLongPtr(window, ExtendedStyle) & ToolWindow) == 0;
    }

    /// <summary>Asks something about the process of a window.</summary>
    private static unsafe string? Look(nint window, Func<nint, string?> ask)
    {
        uint id;
        Win32.GetWindowThreadProcessId(window, &id);
        var process = Win32.OpenProcess(MayLook, false, id);
        if (process == 0) return null;
        try
        {
            return ask(process);
        }
        finally
        {
            Win32.CloseHandle(process);
        }
    }

    private static unsafe string? PathOf(nint process)
    {
        var name = stackalloc char[1024];
        uint length = 1024;
        return Win32.QueryFullProcessImageName(process, 0, name, &length) ? new string(name, 0, (int)length) : null;
    }

    private static unsafe string? FamilyOf(nint process)
    {
        var name = stackalloc char[256];
        uint length = 256;
        var result = Win32.GetPackageFamilyName(process, &length, name);
        if (result is not (0 or NoPackage)) Trouble.Note($"the package of a program is unknown, error {result}");
        // It counts the zero at the end.
        return result == 0 && length > 1 ? new string(name, 0, (int)length - 1) : null;
    }

    [UnmanagedCallersOnly(CallConvs = new[] { typeof(CallConvStdcall) })]
    private static int Note(nint window, nint list)
    {
        ((List<nint>)GCHandle.FromIntPtr(list).Target!).Add(window);
        return 1;
    }
}
