using System.Runtime.InteropServices;

// Libraries come from Windows, or from the folder of the program, which has those for its windows.
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32 | DllImportSearchPath.AssemblyDirectory)]

namespace Screenshot.Studio.Desktop;

/// <summary>Functions of Windows, under the names that its documentation has for them.</summary>
internal static unsafe partial class Win32
{
    [LibraryImport("kernel32.dll", EntryPoint = "SetDllDirectoryW", SetLastError = true, StringMarshalling = StringMarshalling.Utf16)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetDllDirectory(string folder);

    [LibraryImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool GetUserPreferredUILanguages(uint flags, uint* count, char* names, uint* length);

    [LibraryImport("user32.dll", EntryPoint = "MessageBoxW", StringMarshalling = StringMarshalling.Utf16)]
    public static partial int MessageBox(nint window, string text, string title, uint kind);

    [LibraryImport("user32.dll")]
    public static partial uint GetDpiForWindow(nint window);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetForegroundWindow(nint window);

    [LibraryImport("user32.dll")]
    public static partial nint GetAncestor(nint window, uint kind);

    [LibraryImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetWindowDisplayAffinity(nint window, uint affinity);

    [LibraryImport("user32.dll")]
    public static partial nint SetWinEventHook(
        uint first, uint last, nint library, delegate* unmanaged[Stdcall]<nint, uint, nint, int, int, uint, uint, void> tell, uint process,
        uint thread, uint flags);

    [LibraryImport("user32.dll")]
    public static partial nint GetKeyboardLayout(uint thread);

    [LibraryImport("user32.dll", EntryPoint = "MapVirtualKeyExW")]
    public static partial uint MapVirtualKeyEx(uint code, uint kind, nint layout);

    // For the pictures that the program takes of itself

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetCursorPos(int x, int y);

    [LibraryImport("dwmapi.dll")]
    public static partial int DwmFlush();

    [LibraryImport("dwmapi.dll")]
    public static partial int DwmGetWindowAttribute(nint window, uint attribute, Edges* value, uint size);

    [LibraryImport("user32.dll")]
    public static partial nint GetDC(nint window);

    [LibraryImport("user32.dll")]
    public static partial int ReleaseDC(nint window, nint device);

    [LibraryImport("gdi32.dll")]
    public static partial nint CreateCompatibleDC(nint device);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool DeleteDC(nint device);

    [LibraryImport("gdi32.dll")]
    public static partial nint CreateDIBSection(nint device, BitmapHeader* header, uint usage, byte** pixels, nint section, uint offset);

    [LibraryImport("gdi32.dll")]
    public static partial nint SelectObject(nint device, nint item);

    [LibraryImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool DeleteObject(nint item);

    [LibraryImport("gdi32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool BitBlt(nint to, int x, int y, int width, int height, nint from, int fromX, int fromY, uint how);

    /// <summary><c>RECT</c></summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct Edges
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    /// <summary><c>BITMAPINFOHEADER</c></summary>
    [StructLayout(LayoutKind.Sequential)]
    public struct BitmapHeader
    {
        public uint Size;
        public int Width;
        public int Height;
        public ushort Planes;
        public ushort BitCount;
        public uint Compression;
        public uint SizeImage;
        public int HorizontalResolution;
        public int VerticalResolution;
        public uint ColorsUsed;
        public uint ColorsImportant;
    }
}
